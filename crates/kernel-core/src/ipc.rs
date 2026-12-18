//! Native IPC object models: endpoints, notifications, and shared memory.
//!
//! These are the portable, host-tested state machines behind the M3.2 kernel
//! objects. Capability lookup enforces SEND/RECV/SIGNAL/WAIT/MAP rights; these
//! models enforce queue bounds, FIFO order, badges, event coalescing, and
//! mapping counts. The kernel syscall layer and actual frame mappings are
//! wired in the following increment.

#![forbid(unsafe_code)]

use funos_abi::{Badge, Error, Message, SysResult};

use crate::sched::{SchedulerN, ThreadId};
use crate::wait::WaitQueue;

/// A message delivered to a receiver, including the sender capability badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReceivedMessage {
    message: Message,
    sender_badge: Badge,
}

impl ReceivedMessage {
    pub const fn message(self) -> Message {
        self.message
    }

    pub const fn sender_badge(self) -> Badge {
        self.sender_badge
    }
}

/// A capability carried by one queued message. The object reference is owned
/// by the endpoint queue until the receiver installs it in a capability table.
/// Values are raw so this portable model does not depend on kernel object types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapTransfer {
    object: u32,
    rights: u32,
    badge: u32,
}

impl CapTransfer {
    pub const fn new(object: u32, rights: u32, badge: u32) -> CapTransfer {
        CapTransfer {
            object,
            rights,
            badge,
        }
    }

    pub const fn object(self) -> u32 {
        self.object
    }

    pub const fn rights(self) -> u32 {
        self.rights
    }

    pub const fn badge(self) -> u32 {
        self.badge
    }
}

/// Bounded asynchronous message queue. `Q` is the number of queued messages;
/// `W` is the number of waiters tracked per direction. Neither is an ABI
/// constant. A message may carry one capability; normal `try_recv` refuses a
/// head message with a transfer so a queue reference cannot be silently lost.
pub struct Endpoint<const Q: usize = 8, const W: usize = 8> {
    queue: [Message; Q],
    badges: [Badge; Q],
    transfers: [Option<CapTransfer>; Q],
    head: usize,
    len: usize,
    senders: WaitQueue<W>,
    receivers: WaitQueue<W>,
}

impl<const Q: usize, const W: usize> Endpoint<Q, W> {
    pub const fn new() -> Endpoint<Q, W> {
        Endpoint {
            queue: [Message::EMPTY; Q],
            badges: [Badge::NONE; Q],
            transfers: [None; Q],
            head: 0,
            len: 0,
            senders: WaitQueue::new(),
            receivers: WaitQueue::new(),
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn is_full(&self) -> bool {
        self.len == Q
    }

    pub fn try_send(&mut self, message: Message, badge: Badge) -> SysResult<()> {
        self.try_send_with_transfer(message, badge, None)
    }

    pub fn try_send_with_transfer(
        &mut self,
        message: Message,
        badge: Badge,
        transfer: Option<CapTransfer>,
    ) -> SysResult<()> {
        if self.len == Q {
            return Err(Error::WouldBlock);
        }
        let index = (self.head + self.len) % Q;
        self.queue[index] = message;
        self.badges[index] = badge;
        self.transfers[index] = transfer;
        self.len += 1;
        Ok(())
    }

    pub fn try_recv(&mut self) -> Option<ReceivedMessage> {
        if self.head_has_transfer() {
            return None;
        }
        self.try_recv_with_transfer().map(|(received, _)| received)
    }

    pub fn try_recv_with_transfer(&mut self) -> Option<(ReceivedMessage, Option<CapTransfer>)> {
        if self.len == 0 {
            return None;
        }
        let received = ReceivedMessage {
            message: self.queue[self.head],
            sender_badge: self.badges[self.head],
        };
        let transfer = self.transfers[self.head].take();
        self.head = (self.head + 1) % Q;
        self.len -= 1;
        Some((received, transfer))
    }

    /// Inspect the head message without removing it. Used to install a
    /// transferred capability before the message is dequeued.
    pub fn peek_with_transfer(&self) -> Option<(ReceivedMessage, Option<CapTransfer>)> {
        if self.len == 0 {
            return None;
        }
        Some((
            ReceivedMessage {
                message: self.queue[self.head],
                sender_badge: self.badges[self.head],
            },
            self.transfers[self.head],
        ))
    }

    pub fn head_has_transfer(&self) -> bool {
        self.len > 0 && self.transfers[self.head].is_some()
    }

    /// Enqueue a message and wake one receiver. A full endpoint returns
    /// `WouldBlock`; the caller registers on the sender wait queue and retries
    /// after a receiver drains a message.
    pub fn send<const N: usize>(
        &mut self,
        message: Message,
        badge: Badge,
        scheduler: &mut SchedulerN<N>,
    ) -> SysResult<()> {
        self.try_send(message, badge)?;
        self.receivers.wake_one(scheduler);
        Ok(())
    }

    /// Dequeue one message and wake one waiting sender.
    pub fn recv<const N: usize>(
        &mut self,
        scheduler: &mut SchedulerN<N>,
    ) -> SysResult<ReceivedMessage> {
        let received = self.try_recv().ok_or(Error::WouldBlock)?;
        self.senders.wake_one(scheduler);
        Ok(received)
    }

    pub fn register_sender(&mut self, id: ThreadId) -> bool {
        self.senders.push(id)
    }

    pub fn register_receiver(&mut self, id: ThreadId) -> bool {
        self.receivers.push(id)
    }

    pub fn cancel_sender(&mut self, id: ThreadId) -> bool {
        self.senders.remove(id)
    }

    /// Pop one blocked sender waiter. The kernel wakes it through its scheduler
    /// after the endpoint lock is released.
    pub fn pop_sender_waiter(&mut self) -> Option<ThreadId> {
        self.senders.pop()
    }

    /// Pop one blocked receiver waiter.
    pub fn pop_receiver_waiter(&mut self) -> Option<ThreadId> {
        self.receivers.pop()
    }

    pub fn cancel_receiver(&mut self, id: ThreadId) -> bool {
        self.receivers.remove(id)
    }

    pub fn sender_waiters(&self) -> usize {
        self.senders.len()
    }

    pub fn receiver_waiters(&self) -> usize {
        self.receivers.len()
    }
}

impl<const Q: usize, const W: usize> Default for Endpoint<Q, W> {
    fn default() -> Endpoint<Q, W> {
        Endpoint::new()
    }
}

/// Coalesced 32-bit event word. `signal` ORs bits and wakes all waiters; `take`
/// atomically returns and clears the requested bits.
pub struct Notification<const W: usize = 8> {
    word: u32,
    waiters: WaitQueue<W>,
}

impl<const W: usize> Notification<W> {
    pub const fn new() -> Notification<W> {
        Notification {
            word: 0,
            waiters: WaitQueue::new(),
        }
    }

    pub const fn word(&self) -> u32 {
        self.word
    }

    /// Set event bits without waking waiters. Used by kernel paths that do not
    /// yet expose blocking waits, and as the single bit-update implementation
    /// for `signal`.
    pub fn signal_bits(&mut self, mask: u32) -> u32 {
        self.word |= mask;
        self.word
    }

    pub fn signal<const N: usize>(&mut self, mask: u32, scheduler: &mut SchedulerN<N>) -> u32 {
        let word = self.signal_bits(mask);
        if mask != 0 {
            self.waiters.wake_all(scheduler);
        }
        word
    }

    pub fn take(&mut self, mask: u32) -> SysResult<u32> {
        let taken = self.word & mask;
        if taken == 0 {
            return Err(Error::WouldBlock);
        }
        self.word &= !mask;
        Ok(taken)
    }

    pub fn register_waiter(&mut self, id: ThreadId) -> bool {
        self.waiters.push(id)
    }

    pub fn cancel_waiter(&mut self, id: ThreadId) -> bool {
        self.waiters.remove(id)
    }

    pub fn pop_waiter(&mut self) -> Option<ThreadId> {
        self.waiters.pop()
    }

    pub fn waiters(&self) -> usize {
        self.waiters.len()
    }
}

impl<const W: usize> Default for Notification<W> {
    fn default() -> Notification<W> {
        Notification::new()
    }
}

/// Page-granular shared-memory object metadata. Physical frame ownership and
/// user mappings are integrated with the address-space layer in M3.3.
pub struct SharedMemory {
    pages: usize,
    mappings: u32,
}

impl SharedMemory {
    pub const fn empty() -> SharedMemory {
        SharedMemory {
            pages: 0,
            mappings: 0,
        }
    }

    pub fn new(pages: usize) -> SysResult<SharedMemory> {
        if pages == 0 {
            return Err(Error::InvalidArgument);
        }
        Ok(SharedMemory { pages, mappings: 0 })
    }

    pub const fn pages(&self) -> usize {
        self.pages
    }

    pub const fn mappings(&self) -> u32 {
        self.mappings
    }

    pub fn attach(&mut self) -> SysResult<()> {
        match self.mappings.checked_add(1) {
            Some(next) => {
                self.mappings = next;
                Ok(())
            }
            None => Err(Error::Overflow),
        }
    }

    pub fn detach(&mut self) -> SysResult<()> {
        if self.mappings == 0 {
            return Err(Error::InvalidArgument);
        }
        self.mappings -= 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{CapTransfer, Endpoint, Notification, SharedMemory};
    use crate::sched::{Scheduler, ThreadId, ThreadKind, ThreadState};
    use funos_abi::{Badge, Error, Message};

    fn ready(scheduler: &mut Scheduler, priority: u8, context: usize) -> ThreadId {
        let id = scheduler.reserve(priority, ThreadKind::Kernel).unwrap();
        assert!(scheduler.publish(id, context, 0, 0, 0, 0));
        id
    }

    fn idle(scheduler: &mut Scheduler) -> ThreadId {
        let id = scheduler.reserve(7, ThreadKind::Idle).unwrap();
        assert!(scheduler.publish(id, 0x99, 0, 0, 0, 0));
        assert!(scheduler.set_idle(id));
        id
    }

    #[test]
    fn endpoint_queue_is_fifo_bounded_and_preserves_badges() {
        let mut endpoint = Endpoint::<2, 4>::new();
        let first = Message::new(1);
        let second = Message::new(2);
        assert!(endpoint.try_send(first, Badge::new(10)).is_ok());
        assert!(endpoint.try_send(second, Badge::new(20)).is_ok());
        assert_eq!(
            endpoint.try_send(Message::new(3), Badge::NONE),
            Err(Error::WouldBlock)
        );
        let a = endpoint.try_recv().unwrap();
        let b = endpoint.try_recv().unwrap();
        assert_eq!(a.message().tag, 1);
        assert_eq!(a.sender_badge(), Badge::new(10));
        assert_eq!(b.message().tag, 2);
        assert_eq!(b.sender_badge(), Badge::new(20));
        assert!(endpoint.try_recv().is_none());
        assert!(endpoint.is_empty());
    }

    #[test]
    fn endpoint_carries_one_capability_per_message() {
        let mut endpoint = Endpoint::<3, 4>::new();
        let transfer = CapTransfer::new(0x1234_0001, 0x15, 0x99);
        endpoint
            .try_send_with_transfer(Message::new(1), Badge::new(7), Some(transfer))
            .unwrap();
        endpoint.try_send(Message::new(2), Badge::NONE).unwrap();
        assert!(endpoint.head_has_transfer());
        assert!(endpoint.try_recv().is_none());
        assert_eq!(endpoint.peek_with_transfer().unwrap().1, Some(transfer));
        let (received, carried) = endpoint.try_recv_with_transfer().unwrap();
        assert_eq!(received.message().tag, 1);
        assert_eq!(received.sender_badge(), Badge::new(7));
        assert_eq!(carried, Some(transfer));
        let (received, carried) = endpoint.try_recv_with_transfer().unwrap();
        assert_eq!(received.message().tag, 2);
        assert_eq!(carried, None);
        assert!(!endpoint.head_has_transfer());
    }

    #[test]
    fn endpoint_wakes_receiver_and_sender() {
        let mut scheduler = Scheduler::new();
        let receiver = ready(&mut scheduler, 1, 0x10);
        let idle = idle(&mut scheduler);
        let mut endpoint = Endpoint::<2, 4>::new();
        assert_eq!(scheduler.start(), Some(receiver));
        assert_eq!(endpoint.recv(&mut scheduler), Err(Error::WouldBlock));
        assert!(endpoint.register_receiver(receiver));
        assert_eq!(scheduler.block_current_and_switch(0x11), Some(idle));
        endpoint
            .send(Message::new(5), Badge::new(7), &mut scheduler)
            .unwrap();
        assert_eq!(scheduler.state(receiver), Some(ThreadState::Ready));
        assert_eq!(endpoint.receiver_waiters(), 0);
        assert_eq!(scheduler.preempt(0x30), Some(receiver));
        let received = endpoint.recv(&mut scheduler).unwrap();
        assert_eq!(received.message().tag, 5);
        assert_eq!(received.sender_badge(), Badge::new(7));

        assert!(scheduler.mark_dead(receiver));
        let sender = ready(&mut scheduler, 1, 0x40);
        assert_eq!(scheduler.preempt(0x41), Some(sender));
        assert!(endpoint.try_send(Message::new(6), Badge::NONE).is_ok());
        assert!(endpoint.try_send(Message::new(7), Badge::NONE).is_ok());
        assert_eq!(
            endpoint.try_send(Message::new(8), Badge::NONE),
            Err(Error::WouldBlock)
        );
        assert!(endpoint.register_sender(sender));
        assert_eq!(scheduler.block_current_and_switch(0x42), Some(idle));
        endpoint.recv(&mut scheduler).unwrap();
        assert_eq!(scheduler.state(sender), Some(ThreadState::Ready));
        assert_eq!(endpoint.sender_waiters(), 0);
    }

    #[test]
    fn notification_coalesces_and_wakes_all_waiters() {
        let mut scheduler = Scheduler::new();
        let first = ready(&mut scheduler, 1, 0x10);
        let second = ready(&mut scheduler, 1, 0x20);
        let idle = idle(&mut scheduler);
        let mut notification = Notification::<4>::new();
        assert_eq!(scheduler.start(), Some(first));
        assert!(notification.register_waiter(first));
        assert_eq!(scheduler.block_current_and_switch(0x11), Some(second));
        assert!(notification.register_waiter(second));
        assert_eq!(scheduler.block_current_and_switch(0x21), Some(idle));
        assert_eq!(notification.signal(0b101, &mut scheduler), 0b101);
        assert_eq!(scheduler.state(first), Some(ThreadState::Ready));
        assert_eq!(scheduler.state(second), Some(ThreadState::Ready));
        assert_eq!(notification.waiters(), 0);
        assert_eq!(notification.take(0b101), Ok(0b101));
        assert_eq!(notification.take(0b101), Err(Error::WouldBlock));
        assert_eq!(notification.word(), 0);
    }

    #[test]
    fn notification_signal_bits_does_not_need_a_scheduler() {
        let mut notification = Notification::<4>::new();
        assert_eq!(notification.signal_bits(0b101), 0b101);
        assert_eq!(notification.signal_bits(0b10), 0b111);
        assert_eq!(notification.take(0b010), Ok(0b010));
        assert_eq!(notification.word(), 0b101);
    }

    #[test]
    fn shared_memory_tracks_mappings() {
        assert!(SharedMemory::new(0).is_err());
        let mut memory = SharedMemory::new(3).unwrap();
        assert_eq!(memory.pages(), 3);
        assert_eq!(memory.mappings(), 0);
        memory.attach().unwrap();
        memory.attach().unwrap();
        assert_eq!(memory.mappings(), 2);
        memory.detach().unwrap();
        assert_eq!(memory.mappings(), 1);
        memory.detach().unwrap();
        assert_eq!(memory.detach(), Err(Error::InvalidArgument));
    }
}
