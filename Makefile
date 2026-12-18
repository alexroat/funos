SHELL := /bin/sh
.SUFFIXES:

TARGETS := x86_32 x86_64 arm32 arm64
BUILD_TARGETS := $(addprefix build-,$(TARGETS))
PANIC_TARGETS := $(addprefix panic-,$(TARGETS))
SMOKE_TARGETS := $(addprefix smoke-,$(TARGETS))
SMOKE_PANIC_TARGETS := $(addprefix smoke-panic-,$(TARGETS))
RUN_TARGETS := $(addprefix run-,$(TARGETS))
USER_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
USER_SMOKE_BUILD_TARGETS := $(addprefix user-smoke-build-,$(USER_SMOKE_TARGETS))
USER_SMOKE_RUN_TARGETS := $(addprefix user-smoke-,$(USER_SMOKE_TARGETS))
USER_FAULT_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
USER_FAULT_SMOKE_BUILD_TARGETS := $(addprefix user-fault-smoke-build-,$(USER_FAULT_SMOKE_TARGETS))
USER_FAULT_SMOKE_RUN_TARGETS := $(addprefix user-fault-smoke-,$(USER_FAULT_SMOKE_TARGETS))
SCHED_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
SCHED_SMOKE_BUILD_TARGETS := $(addprefix sched-smoke-build-,$(SCHED_SMOKE_TARGETS))
SCHED_SMOKE_RUN_TARGETS := $(addprefix sched-smoke-,$(SCHED_SMOKE_TARGETS))
TASK_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_SMOKE_BUILD_TARGETS := $(addprefix task-smoke-build-,$(TASK_SMOKE_TARGETS))
TASK_SMOKE_RUN_TARGETS := $(addprefix task-smoke-,$(TASK_SMOKE_TARGETS))
TASK_FAULT_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_FAULT_SMOKE_BUILD_TARGETS := $(addprefix task-fault-smoke-build-,$(TASK_FAULT_SMOKE_TARGETS))
TASK_FAULT_SMOKE_RUN_TARGETS := $(addprefix task-fault-smoke-,$(TASK_FAULT_SMOKE_TARGETS))
TASK_GUARD_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_GUARD_SMOKE_BUILD_TARGETS := $(addprefix task-guard-smoke-build-,$(TASK_GUARD_SMOKE_TARGETS))
TASK_GUARD_SMOKE_RUN_TARGETS := $(addprefix task-guard-smoke-,$(TASK_GUARD_SMOKE_TARGETS))
TASK_BADPTR_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_BADPTR_SMOKE_BUILD_TARGETS := $(addprefix task-badptr-smoke-build-,$(TASK_BADPTR_SMOKE_TARGETS))
TASK_BADPTR_SMOKE_RUN_TARGETS := $(addprefix task-badptr-smoke-,$(TASK_BADPTR_SMOKE_TARGETS))
TASK_MULTI_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_MULTI_SMOKE_BUILD_TARGETS := $(addprefix task-multi-smoke-build-,$(TASK_MULTI_SMOKE_TARGETS))
TASK_MULTI_SMOKE_RUN_TARGETS := $(addprefix task-multi-smoke-,$(TASK_MULTI_SMOKE_TARGETS))
TASK_TIMER_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_TIMER_SMOKE_BUILD_TARGETS := $(addprefix task-timer-smoke-build-,$(TASK_TIMER_SMOKE_TARGETS))
TASK_TIMER_SMOKE_RUN_TARGETS := $(addprefix task-timer-smoke-,$(TASK_TIMER_SMOKE_TARGETS))
TASK_TLB_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_TLB_SMOKE_BUILD_TARGETS := $(addprefix task-tlb-smoke-build-,$(TASK_TLB_SMOKE_TARGETS))
TASK_TLB_SMOKE_RUN_TARGETS := $(addprefix task-tlb-smoke-,$(TASK_TLB_SMOKE_TARGETS))
TASK_STRESS_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
TASK_STRESS_SMOKE_BUILD_TARGETS := $(addprefix task-stress-smoke-build-,$(TASK_STRESS_SMOKE_TARGETS))
TASK_STRESS_SMOKE_RUN_TARGETS := $(addprefix task-stress-smoke-,$(TASK_STRESS_SMOKE_TARGETS))
TASK_IPC_SMOKE_TARGETS := arm64
TASK_IPC_SMOKE_BUILD_TARGETS := $(addprefix task-ipc-smoke-build-,$(TASK_IPC_SMOKE_TARGETS))
TASK_IPC_SMOKE_RUN_TARGETS := $(addprefix task-ipc-smoke-,$(TASK_IPC_SMOKE_TARGETS))
SMP_SMOKE_TARGETS := x86_32 x86_64 arm32 arm64
SMP_SMOKE_RUN_TARGETS := $(addprefix smp-smoke-,$(SMP_SMOKE_TARGETS))
SMP_SCHED_SMOKE_TARGETS := arm64 x86_64 x86_32 arm32
SMP_SCHED_SMOKE_BUILD_TARGETS := $(addprefix smp-sched-smoke-build-,$(SMP_SCHED_SMOKE_TARGETS))
SMP_SCHED_SMOKE_RUN_TARGETS := $(addprefix smp-sched-smoke-,$(SMP_SCHED_SMOKE_TARGETS))
SMP_TLB_SMOKE_TARGETS := arm64 x86_64 x86_32 arm32
SMP_TLB_SMOKE_RUN_TARGETS := $(addprefix smp-tlb-smoke-,$(SMP_TLB_SMOKE_TARGETS))
SMP_IPC_SMOKE_TARGETS := arm64 x86_64 x86_32 arm32
SMP_IPC_SMOKE_BUILD_TARGETS := $(addprefix smp-ipc-smoke-build-,$(SMP_IPC_SMOKE_TARGETS))
SMP_IPC_SMOKE_RUN_TARGETS := $(addprefix smp-ipc-smoke-,$(SMP_IPC_SMOKE_TARGETS))
SMP_USER_SMOKE_TARGETS := arm64 x86_64 x86_32 arm32
SMP_USER_SMOKE_BUILD_TARGETS := $(addprefix smp-user-smoke-build-,$(SMP_USER_SMOKE_TARGETS))
SMP_USER_SMOKE_RUN_TARGETS := $(addprefix smp-user-smoke-,$(SMP_USER_SMOKE_TARGETS))
SMP_EXEC_SMOKE_TARGETS := arm64
SMP_EXEC_SMOKE_BUILD_TARGETS := $(addprefix smp-exec-smoke-build-,$(SMP_EXEC_SMOKE_TARGETS))
SMP_EXEC_SMOKE_RUN_TARGETS := $(addprefix smp-exec-smoke-,$(SMP_EXEC_SMOKE_TARGETS))
SMP_IRQ_TLB_SMOKE_TARGETS := arm64 x86_64 x86_32 arm32
SMP_IRQ_TLB_SMOKE_BUILD_TARGETS := $(addprefix smp-irq-tlb-smoke-build-,$(SMP_IRQ_TLB_SMOKE_TARGETS))
SMP_IRQ_TLB_SMOKE_RUN_TARGETS := $(addprefix smp-irq-tlb-smoke-,$(SMP_IRQ_TLB_SMOKE_TARGETS))
SMP_TLB_MULTI_SMOKE_TARGETS := arm64 x86_64 x86_32 arm32
SMP_TLB_MULTI_SMOKE_BUILD_TARGETS := $(addprefix smp-tlb-multi-smoke-build-,$(SMP_TLB_MULTI_SMOKE_TARGETS))
SMP_TLB_MULTI_SMOKE_RUN_TARGETS := $(addprefix smp-tlb-multi-smoke-,$(SMP_TLB_MULTI_SMOKE_TARGETS))
INIT_IMAGE_ARM64 := out/arm64/init.elf
CHILD_IMAGE_ARM64 := out/arm64/child.elf
CONSOLE_IMAGE_ARM64 := out/arm64/console.elf
SHELL_IMAGE_ARM64 := out/arm64/shell.elf
SHARED_IMAGE_ARM64 := out/arm64/shared.elf
NOTIFIER_IMAGE_ARM64 := out/arm64/notifier.elf
DEVICE_MANAGER_IMAGE_ARM64 := out/arm64/device-manager.elf
EXECSTRESS_IMAGE_ARM64 := out/arm64/execstress.elf
BLOCK_IMAGE_ARM64 := out/arm64/block.elf
BLOCK_DISK_ARM64 := out/arm64/block.img
FS_IMAGE_ARM64 := out/arm64/fs.elf
NET_IMAGE_ARM64 := out/arm64/net.elf
AUDIO_IMAGE_ARM64 := out/arm64/audio.elf
AUDIO_BACKEND ?= coreaudio
H618_DIR := out/h618
H618_KERNEL_ELF := $(H618_DIR)/funos.elf
H618_KERNEL_BIN := $(H618_DIR)/funos.bin
H618_SERIAL_DTB_DIR := $(H618_DIR)/serial-dtb
H618_SERIAL_KERNEL_ELF := $(H618_DIR)/funos-init.elf
H618_SERIAL_KERNEL_BIN := $(H618_DIR)/funos-init.bin
H618_SERIAL_INITRD := $(H618_DIR)/initrd.img
H618_SERIAL_BOOT_CMD := $(H618_DIR)/boot-serial.cmd
H618_SERIAL_BOOT_SCR := $(H618_DIR)/boot-serial.scr
DTC ?= dtc
DISPLAY_IMAGE_ARM64 := out/arm64/display.elf
INPUT_IMAGE_ARM64 := out/arm64/input.elf
TERMINAL_IMAGE_ARM64 := out/arm64/terminal.elf
DESKTOP_IMAGE_ARM64 := out/arm64/desktop.elf
INIT_DESKTOP_IMAGE_ARM64 := out/arm64/init-desktop.elf
INITRD_IMAGE_ARM64 := out/arm64/initrd.img
H618_INITRD := $(H618_DIR)/initrd-base.img
INITRD_DESKTOP_IMAGE_ARM64 := out/arm64/initrd-desktop.img
DESKTOP_DISK_ARM64 := out/arm64/desktop.img
POSIX_HELLO_ELF := out/arm64/hello.elf
POSIX_CFILE_ELF := out/arm64/cfiletest.elf
POSIX_STDIN_ELF := out/arm64/stdintest.elf
POSIX_DIR_ELF := out/arm64/dirtest.elf
POSIX_SHELL_ELF := out/arm64/sh.elf
POSIX_UTIL_ELF := out/arm64/u.elf
POSIX_SERVICE_IMAGE_ARM64 := out/arm64/posix.elf

INIT_IMAGE_X86_64 := out/x86_64/init.elf
CHILD_IMAGE_X86_64 := out/x86_64/child.elf
CONSOLE_IMAGE_X86_64 := out/x86_64/console.elf
SHELL_IMAGE_X86_64 := out/x86_64/shell.elf
SHARED_IMAGE_X86_64 := out/x86_64/shared.elf
NOTIFIER_IMAGE_X86_64 := out/x86_64/notifier.elf
DEVICE_MANAGER_IMAGE_X86_64 := out/x86_64/device-manager.elf
EXECSTRESS_IMAGE_X86_64 := out/x86_64/execstress.elf
DISPLAY_IMAGE_X86_64 := out/x86_64/display.elf
INPUT_IMAGE_X86_64 := out/x86_64/input.elf
TERMINAL_IMAGE_X86_64 := out/x86_64/terminal.elf
INITRD_IMAGE_X86_64 := out/x86_64/initrd.img

ROOT := $(CURDIR)
PYTHON ?= python3
RUSTC ?= rustc
RUSTC_SYSROOT := $(shell $(RUSTC) --print sysroot)
HOST_TRIPLE := $(shell $(RUSTC) -vV | sed -n 's/^host: //p')
RUST_LD := $(RUSTC_SYSROOT)/lib/rustlib/$(HOST_TRIPLE)/bin/rust-lld
CB_SOURCES := $(shell find vendor/compiler_builtins/src -type f 2>/dev/null)
uc = $(shell printf '%s' '$1' | tr '[:lower:]' '[:upper:]')

.PHONY: all build check-toolchain test-host runner-self-test clippy fmt fmt-check \
        smoke smoke-panic user-smoke user-fault-smoke sched-smoke task-smoke task-fault-smoke \
        task-guard-smoke task-badptr-smoke task-multi-smoke task-timer-smoke task-tlb-smoke task-stress-smoke task-ipc-smoke smp-smoke $(SMP_SMOKE_RUN_TARGETS) smp-sched-smoke $(SMP_SCHED_SMOKE_BUILD_TARGETS) $(SMP_SCHED_SMOKE_RUN_TARGETS) smp-tlb-smoke $(SMP_TLB_SMOKE_RUN_TARGETS) smp-ipc-smoke $(SMP_IPC_SMOKE_BUILD_TARGETS) $(SMP_IPC_SMOKE_RUN_TARGETS) smp-user-smoke $(SMP_USER_SMOKE_BUILD_TARGETS) $(SMP_USER_SMOKE_RUN_TARGETS) smp-exec-smoke $(SMP_EXEC_SMOKE_BUILD_TARGETS) $(SMP_EXEC_SMOKE_RUN_TARGETS) smp-irq-tlb-smoke $(SMP_IRQ_TLB_SMOKE_BUILD_TARGETS) $(SMP_IRQ_TLB_SMOKE_RUN_TARGETS) smp-tlb-multi-smoke $(SMP_TLB_MULTI_SMOKE_BUILD_TARGETS) $(SMP_TLB_MULTI_SMOKE_RUN_TARGETS) ap-smoke ap-smoke-x86_64 ap-smoke-x86_32 ap-smoke-arm32 ap-init-smoke ap-smoke-arm64 ap-init-smoke-arm64 m4b-block-smoke m4b-block-smoke-arm64 m4b-fs-smoke m4b-fs-smoke-arm64 m4b-fs-demo posix-hello-build posix-hello-smoke posix-hello-smoke-arm64 posix-file-build posix-file-smoke posix-file-smoke-arm64 posix-stdin-smoke posix-stdin-smoke-arm64 posix-dir-smoke posix-dir-smoke-arm64 posix-shell-smoke posix-shell-smoke-arm64 m4c-net-smoke m4c-net-smoke-arm64 m4c-audio-smoke m4c-audio-smoke-arm64 m4c-audio-demo desktop-smoke desktop-smoke-arm64 desktop-mouse-smoke desktop-mouse-smoke-arm64 desktop-posix-smoke desktop-posix-smoke-arm64 desktop-demo initrd-desktop initrd-desktop-image-arm64 h618-build h618-check h618-firmware h618-sd h618-serial-build h618-serial-check h618-serial-sd init-smoke shell-smoke exec-smoke init-image-arm64 initrd-image-arm64 init-image-x86_64 initrd-image-x86_64 init-smoke-build-x86_64 init-smoke-x86_64 m4a-probe-smoke m4a-probe-smoke-arm64 m4a-probe-smoke-x86_64 m4a-display-smoke m4a-display-smoke-arm64 m4a-display-smoke-x86_64 m4a-input-smoke m4a-input-smoke-arm64 m4a-input-smoke-x86_64 h3-smoke h3-smoke-build m4a-terminal-smoke m4a-terminal-smoke-arm64 m4a-terminal-smoke-x86_64 m4a-terminal-scrollback-smoke m4a-terminal-scrollback-smoke-arm64 m4a-terminal-scrollback-smoke-x86_64 exec-smoke-x86_64 shell-smoke-x86_64 run ci size-check metrics clean \
        $(BUILD_TARGETS) $(PANIC_TARGETS) $(SMOKE_TARGETS) \
        $(SMOKE_PANIC_TARGETS) $(RUN_TARGETS) $(USER_SMOKE_BUILD_TARGETS) \
        $(USER_SMOKE_RUN_TARGETS) $(USER_FAULT_SMOKE_BUILD_TARGETS) \
        $(USER_FAULT_SMOKE_RUN_TARGETS) $(SCHED_SMOKE_BUILD_TARGETS) \
        $(SCHED_SMOKE_RUN_TARGETS) $(TASK_SMOKE_BUILD_TARGETS) \
        $(TASK_SMOKE_RUN_TARGETS) $(TASK_FAULT_SMOKE_BUILD_TARGETS) \
        $(TASK_FAULT_SMOKE_RUN_TARGETS) $(TASK_GUARD_SMOKE_BUILD_TARGETS) \
        $(TASK_GUARD_SMOKE_RUN_TARGETS) $(TASK_BADPTR_SMOKE_BUILD_TARGETS) \
        $(TASK_BADPTR_SMOKE_RUN_TARGETS) $(TASK_MULTI_SMOKE_BUILD_TARGETS) \
        $(TASK_MULTI_SMOKE_RUN_TARGETS) $(TASK_TIMER_SMOKE_BUILD_TARGETS) \
        $(TASK_TIMER_SMOKE_RUN_TARGETS) $(TASK_TLB_SMOKE_BUILD_TARGETS) \
        $(TASK_TLB_SMOKE_RUN_TARGETS) $(TASK_STRESS_SMOKE_BUILD_TARGETS) \
        $(TASK_STRESS_SMOKE_RUN_TARGETS) $(TASK_IPC_SMOKE_BUILD_TARGETS) \
        $(TASK_IPC_SMOKE_RUN_TARGETS) init-smoke shell-smoke exec-smoke init-smoke-build-arm64 \
        init-smoke-arm64 shell-smoke-arm64 exec-smoke-arm64

all: build

build: check-toolchain $(BUILD_TARGETS)

check-toolchain:
	@sh tools/check-toolchain.sh

# Build the offline rust-src + compiler_builtins sysroot once per target.
target/sysroot/%-funos/.stamp: tools/build-sysroot.sh tools/check-toolchain.sh \
                               targets/%-funos.json $(CB_SOURCES)
	@sh tools/build-sysroot.sh $*-funos targets/$*-funos.json
	@touch $@

$(BUILD_TARGETS): build-%: target/sysroot/%-funos/.stamp targets/%.ld
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target targets/$*-funos.json \
	        -p funos-kernel --target-dir target/build/$*; \
	    cp target/build/$*/$*-funos/release/funos-kernel out/$*/funos-kernel

# Test-only images that panic after the boot summary, used to exercise the
# shared panic handler path.
$(PANIC_TARGETS): panic-%: target/sysroot/%-funos/.stamp targets/%.ld
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features panic-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-panic; \
	    cp target/build/$*-panic/$*-funos/release/funos-kernel out/$*/funos-kernel-panic

smoke: $(SMOKE_TARGETS)

$(SMOKE_TARGETS): smoke-%: build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel --smoke

smoke-panic: $(SMOKE_PANIC_TARGETS)

$(SMOKE_PANIC_TARGETS): smoke-panic-%: panic-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-panic --smoke-panic

user-smoke: $(USER_SMOKE_RUN_TARGETS)

$(USER_SMOKE_BUILD_TARGETS): user-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features user-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-user; \
	    cp target/build/$*-user/$*-funos/release/funos-kernel out/$*/funos-kernel-user-smoke

$(USER_SMOKE_RUN_TARGETS): user-smoke-%: user-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-user-smoke \
	        --smoke --expect "funos: user guards=ok" \
	        --expect "funos-user: hello" --expect "funos: user exit code=42"

user-fault-smoke: $(USER_FAULT_SMOKE_RUN_TARGETS)

$(USER_FAULT_SMOKE_BUILD_TARGETS): user-fault-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features user-fault-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-user-fault; \
	    cp target/build/$*-user-fault/$*-funos/release/funos-kernel out/$*/funos-kernel-user-fault-smoke

$(USER_FAULT_SMOKE_RUN_TARGETS): user-fault-smoke-%: user-fault-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-user-fault-smoke \
	        --smoke --expect "funos: user guards=ok" \
	        --expect "funos-user: about to fault" \
	        --expect "funos: user exception" \
	        --expect "funos: user write-protection fault" \
	        --expect "funos: user fault handled"

sched-smoke: $(SCHED_SMOKE_RUN_TARGETS)

$(SCHED_SMOKE_BUILD_TARGETS): sched-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features sched-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-sched; \
	    cp target/build/$*-sched/$*-funos/release/funos-kernel out/$*/funos-kernel-sched-smoke

$(SCHED_SMOKE_RUN_TARGETS): sched-smoke-%: sched-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-sched-smoke \
	        --smoke --expect "funos: sched starting" \
	        --expect "funos: sched worker=2" --expect "funos: sched preempt ok" \
	        --expect "funos: sched idle" \
	        --require-regex 'funos: sched idle ticks=[1-9][0-9]*'

task-smoke: $(TASK_SMOKE_RUN_TARGETS)

$(TASK_SMOKE_BUILD_TARGETS): task-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task; \
	    cp target/build/$*-task/$*-funos/release/funos-kernel out/$*/funos-kernel-task-smoke

$(TASK_SMOKE_RUN_TARGETS): task-smoke-%: task-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-smoke \
	        --smoke --expect "funos: capability self-test ok" \
	        --expect "funos: ipc self-test ok" --expect "funos: vm self-test ok" \
	        --expect "funos: process self-test ok" \
	        --expect "funos: shared-memory self-test ok" --expect "funos: task starting" \
	        --expect "funos-user: hello" --expect "funos: task exit code=42" \
	        --expect "funos: task idle" \
	        --require-regex 'funos: task idle ticks=[0-9]+'

task-fault-smoke: $(TASK_FAULT_SMOKE_RUN_TARGETS)

$(TASK_FAULT_SMOKE_BUILD_TARGETS): task-fault-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-fault-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-fault; \
	    cp target/build/$*-task-fault/$*-funos/release/funos-kernel out/$*/funos-kernel-task-fault-smoke

task-guard-smoke: $(TASK_GUARD_SMOKE_RUN_TARGETS)

$(TASK_GUARD_SMOKE_BUILD_TARGETS): task-guard-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-guard-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-guard; \
	    cp target/build/$*-task-guard/$*-funos/release/funos-kernel out/$*/funos-kernel-task-guard-smoke

$(TASK_GUARD_SMOKE_RUN_TARGETS): task-guard-smoke-%: task-guard-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-guard-smoke \
	        --smoke --expect "funos: task starting" \
	        --expect "funos-user: about to guard fault" \
	        --expect "funos: user guard-page fault" \
	        --expect "funos: task fault terminated" \
	        --expect "funos: task idle" \
	        --require-regex 'funos: task idle ticks=[0-9]+'

task-stress-smoke: $(TASK_STRESS_SMOKE_RUN_TARGETS)

$(TASK_STRESS_SMOKE_BUILD_TARGETS): task-stress-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-stress-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-stress; \
	    cp target/build/$*-task-stress/$*-funos/release/funos-kernel out/$*/funos-kernel-task-stress-smoke

$(TASK_STRESS_SMOKE_RUN_TARGETS): task-stress-smoke-%: task-stress-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-stress-smoke \
	        --smoke --expect "funos: stress starting" \
	        --expect "funos-user: about to guard fault" --expect "funos-user: hello" \
	        --expect "funos: task idle" \
	        --require-regex '(?s)(?:.*?funos-user: about to guard fault){4}' \
	        --require-regex '(?s)(?:.*?funos: task fault terminated){4}' \
	        --require-regex '(?s)(?:.*?funos-user: hello){4}' \
	        --require-regex '(?s)(?:.*?funos: task exit code=42){4}' \
	        --require-regex 'funos: task idle ticks=[0-9]+'

task-tlb-smoke: $(TASK_TLB_SMOKE_RUN_TARGETS)

$(TASK_TLB_SMOKE_BUILD_TARGETS): task-tlb-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-tlb-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-tlb; \
	    cp target/build/$*-task-tlb/$*-funos/release/funos-kernel out/$*/funos-kernel-task-tlb-smoke

$(TASK_TLB_SMOKE_RUN_TARGETS): task-tlb-smoke-%: task-tlb-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-tlb-smoke \
	        --smoke --expect "funos: task tlb starting" \
	        --expect "funos-user: timer loop" --expect "funos: tlb shootdown" \
	        --expect "funos: tlb fault observed" \
	        --expect "funos: task fault terminated" --expect "funos: task idle" \
	        --require-regex '(?s)funos: tlb shootdown.*funos: tlb fault observed.*funos: task fault terminated.*funos: task idle ticks=[0-9]+'

task-ipc-smoke: $(TASK_IPC_SMOKE_RUN_TARGETS)

$(TASK_IPC_SMOKE_BUILD_TARGETS): task-ipc-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-ipc-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-ipc; \
	    cp target/build/$*-task-ipc/$*-funos/release/funos-kernel out/$*/funos-kernel-task-ipc-smoke

$(TASK_IPC_SMOKE_RUN_TARGETS): task-ipc-smoke-%: task-ipc-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-ipc-smoke \
	        --smoke --expect "funos: capability self-test ok" \
	        --expect "funos: ipc self-test ok" --expect "funos: vm self-test ok" \
	        --expect "funos: process self-test ok" \
	        --expect "funos: shared-memory self-test ok" --expect "funos: task starting" \
	        --expect "funos-user: ipc ok" --expect "funos: task exit code=42" \
	        --expect "funos: task idle" \
	        --require-regex 'funos: task idle ticks=[0-9]+'

smp-smoke: $(SMP_SMOKE_RUN_TARGETS)

smp-sched-smoke: $(SMP_SCHED_SMOKE_RUN_TARGETS)

smp-user-smoke: $(SMP_USER_SMOKE_RUN_TARGETS)

$(SMP_USER_SMOKE_BUILD_TARGETS): smp-user-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-user-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-smp-user; \
	    cp target/build/$*-smp-user/$*-funos/release/funos-kernel out/$*/funos-kernel-smp-user-smoke

$(SMP_USER_SMOKE_RUN_TARGETS): smp-user-smoke-%: smp-user-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-user-smoke \
	        --smoke --smp 2 --timeout 15 --expect "funos: smp user starting" \
	        --require-regex '(?s)(?:.*funos-user: hello){2}' \
	        --require-regex '(?s)(?:.*funos: task exit code=42){2}'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-user-smoke \
	        --smoke --smp 4 --timeout 15 --expect "funos: smp user starting" \
	        --require-regex '(?s)(?:.*funos-user: hello){4}' \
	        --require-regex '(?s)(?:.*funos: task exit code=42){4}'

smp-irq-tlb-smoke: $(SMP_IRQ_TLB_SMOKE_RUN_TARGETS)

$(SMP_IRQ_TLB_SMOKE_BUILD_TARGETS): smp-irq-tlb-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-irq-tlb-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-smp-irq-tlb; \
	    cp target/build/$*-smp-irq-tlb/$*-funos/release/funos-kernel out/$*/funos-kernel-smp-irq-tlb-smoke

$(SMP_IRQ_TLB_SMOKE_RUN_TARGETS): smp-irq-tlb-smoke-%: smp-irq-tlb-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-irq-tlb-smoke \
	        --smoke --smp 2 --timeout 20 --expect "funos: smp irq tlb stress starting" \
	        --require-regex 'funos: smp irq tlb stress ok rounds=64 cpus=2 ipi=[1-9][0-9]*'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-irq-tlb-smoke \
	        --smoke --smp 4 --timeout 20 --expect "funos: smp irq tlb stress starting" \
	        --require-regex 'funos: smp irq tlb stress ok rounds=64 cpus=4 ipi=[1-9][0-9]*'

smp-tlb-multi-smoke: $(SMP_TLB_MULTI_SMOKE_RUN_TARGETS)

$(SMP_TLB_MULTI_SMOKE_BUILD_TARGETS): smp-tlb-multi-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-tlb-multi-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-smp-tlb-multi; \
	    cp target/build/$*-smp-tlb-multi/$*-funos/release/funos-kernel out/$*/funos-kernel-smp-tlb-multi-smoke

$(SMP_TLB_MULTI_SMOKE_RUN_TARGETS): smp-tlb-multi-smoke-%: smp-tlb-multi-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-tlb-multi-smoke \
	        --smoke --smp 2 --timeout 20 --expect "funos: smp tlb multi stress starting" \
	        --require-regex 'funos: smp tlb multi stress ok rounds=64 cpus=2 initiators=2 shoots=128 ipi=[1-9][0-9]*'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-tlb-multi-smoke \
	        --smoke --smp 4 --timeout 20 --expect "funos: smp tlb multi stress starting" \
	        --require-regex 'funos: smp tlb multi stress ok rounds=64 cpus=4 initiators=4 shoots=256 ipi=[1-9][0-9]*'

smp-exec-smoke: $(SMP_EXEC_SMOKE_RUN_TARGETS)

$(SMP_EXEC_SMOKE_BUILD_TARGETS): smp-exec-smoke-build-%: build-% $(INITRD_IMAGE_ARM64)
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-exec-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-smp-exec; \
	    cp target/build/$*-smp-exec/$*-funos/release/funos-kernel out/$*/funos-kernel-smp-exec-smoke

$(SMP_EXEC_SMOKE_RUN_TARGETS): smp-exec-smoke-%: smp-exec-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-exec-smoke \
	        --smoke --initrd out/arm64/initrd.img --smp 2 --timeout 20 \
	        --expect "funos: smp exec starting" \
	        --require-regex '(?s)(?:.*funos-execstress: start){4}' \
	        --require-regex '(?s)(?:.*funos-child: hello){4}' \
	        --require-regex '(?s)(?:.*funos: task exit code=7){4}'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-exec-smoke \
	        --smoke --initrd out/arm64/initrd.img --smp 4 --timeout 20 \
	        --expect "funos: smp exec starting" \
	        --require-regex '(?s)(?:.*funos-execstress: start){8}' \
	        --require-regex '(?s)(?:.*funos-child: hello){8}' \
	        --require-regex '(?s)(?:.*funos: task exit code=7){8}'

smp-ipc-smoke: $(SMP_IPC_SMOKE_RUN_TARGETS)

$(SMP_IPC_SMOKE_BUILD_TARGETS): smp-ipc-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-ipc-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-smp-ipc; \
	    cp target/build/$*-smp-ipc/$*-funos/release/funos-kernel out/$*/funos-kernel-smp-ipc-smoke

$(SMP_IPC_SMOKE_RUN_TARGETS): smp-ipc-smoke-%: smp-ipc-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-ipc-smoke \
	        --smoke --smp 2 --timeout 15 --expect "funos: smp ipc starting" \
	        --expect "funos: smp ipc signal cpu=1" \
	        --expect "funos-user: smp ipc ok" --expect "funos: task exit code=42" \
	        --require-regex '(?s)funos: smp ipc signal cpu=1.*funos-user: smp ipc ok.*funos: task exit code=42'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-ipc-smoke \
	        --smoke --smp 4 --timeout 15 --expect "funos: smp ipc starting" \
	        --expect "funos: smp ipc signal cpu=1" \
	        --expect "funos-user: smp ipc ok" --expect "funos: task exit code=42" \
	        --require-regex '(?s)funos: smp ipc signal cpu=1.*funos-user: smp ipc ok.*funos: task exit code=42'

smp-tlb-smoke: $(SMP_TLB_SMOKE_RUN_TARGETS)

$(SMP_TLB_SMOKE_RUN_TARGETS): smp-tlb-smoke-%: task-tlb-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-tlb-smoke \
	        --smoke --smp 2 --timeout 20 --expect "funos: task tlb starting" \
	        --expect "funos-user: timer loop" --expect "funos: tlb shootdown" \
	        --expect "funos: tlb fault observed" --expect "funos: task fault terminated" \
	        --expect "funos: task idle" \
	        --require-regex '(?s)funos: tlb shootdown.*funos: tlb fault observed.*funos: task fault terminated.*funos: task idle ticks=[0-9]+'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-tlb-smoke \
	        --smoke --smp 4 --timeout 20 --expect "funos: task tlb starting" \
	        --expect "funos-user: timer loop" --expect "funos: tlb shootdown" \
	        --expect "funos: tlb fault observed" --expect "funos: task fault terminated" \
	        --expect "funos: task idle" \
	        --require-regex '(?s)funos: tlb shootdown.*funos: tlb fault observed.*funos: task fault terminated.*funos: task idle ticks=[0-9]+'

$(SMP_SCHED_SMOKE_BUILD_TARGETS): smp-sched-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-sched-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-smp-sched; \
	    cp target/build/$*-smp-sched/$*-funos/release/funos-kernel out/$*/funos-kernel-smp-sched-smoke

$(SMP_SCHED_SMOKE_RUN_TARGETS): smp-sched-smoke-%: smp-sched-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-sched-smoke \
	        --smoke --smp 2 --timeout 15 \
	        --expect "funos: smp sched starting" --expect "funos: cpu 1 sched worker" \
	        --expect "funos: smp sched ok" --expect "funos: smp ipi=1" \
	        --expect "funos: cpu 1 timer ok" --expect "funos: smp online=2" \
	        --expect "funos: smp tlb ok"
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-smp-sched-smoke \
	        --smoke --smp 4 --timeout 15 \
	        --expect "funos: cpu 3 sched worker" --expect "funos: smp sched ok" \
	        --expect "funos: smp ipi=3" --expect "funos: cpu 3 timer ok" \
	        --expect "funos: smp online=4" --expect "funos: smp tlb ok"


ap-smoke: ap-smoke-arm64 ap-smoke-x86_64 ap-smoke-x86_32 ap-smoke-arm32

ap-smoke-x86_32: build-x86_32
	@$(PYTHON) tools/qemu.py --target x86_32 --kernel out/x86_32/funos-kernel \
	        --smoke --smp 2 --timeout 15 --expect "funos: cpu 1 online" \
	        --expect "funos: smp online=2"
	@$(PYTHON) tools/qemu.py --target x86_32 --kernel out/x86_32/funos-kernel \
	        --smoke --smp 4 --timeout 15 --expect "funos: cpu 3 online" \
	        --expect "funos: smp online=4"

ap-smoke-arm32: build-arm32
	@$(PYTHON) tools/qemu.py --target arm32 --kernel out/arm32/funos-kernel \
	        --smoke --smp 2 --timeout 15 --expect "funos: cpu 1 online" \
	        --expect "funos: smp online=2"
	@$(PYTHON) tools/qemu.py --target arm32 --kernel out/arm32/funos-kernel \
	        --smoke --smp 4 --timeout 15 --expect "funos: cpu 3 online" \
	        --expect "funos: smp online=4"

ap-smoke-x86_64: build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel \
	        --smoke --smp 2 --timeout 15 --expect "funos: cpu 1 online" \
	        --expect "funos: smp online=2"
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel \
	        --smoke --smp 4 --timeout 15 --expect "funos: cpu 3 online" \
	        --expect "funos: smp online=4"

ap-smoke-arm64: build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel \
	        --smoke --smp 2 --expect "funos: cpu 1 online" \
	        --expect "funos: cpu 1 timer ok" --expect "funos: smp online=2" \
	        --expect "funos: smp ap_timers=1"
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel \
	        --smoke --smp 4 --expect "funos: cpu 3 online" \
	        --expect "funos: cpu 3 timer ok" --expect "funos: smp online=4" \
	        --expect "funos: smp ap_timers=3"

ap-init-smoke: ap-init-smoke-arm64

ap-init-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --smp 2 --timeout 15 \
	        --expect "funos: cpu 1 online" --expect "funos: cpu 1 timer ok" \
	        --expect "funos: smp online=2" --expect "funos: smp ap_timers=1" \
	        --expect "funos-init: shared memory ok" \
	        --expect "funos-init: capability transfer ok" \
	        --expect "funos-init: device manager started" \
	        --expect "funos-dmanager: ready" \
	        --expect "funos-init: device probe done" \
	        --expect "funos-init: device irq path ok" \
	        --expect "funos-init: dma buffer mapping ok" \
	        --expect "funos-init: surface mapping ok" --expect "funos> "


$(SMP_SMOKE_RUN_TARGETS): smp-smoke-%: build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel \
	        --smoke --smp 2 --expect "funos: cpus=2" --expect "funos: cpu[1] id=0x1"
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel \
	        --smoke --smp 4 --expect "funos: cpus=4" --expect "funos: cpu[3] id=0x3"

init-image-arm64: $(INIT_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64)

init-image-x86_64: $(INIT_IMAGE_X86_64) $(CHILD_IMAGE_X86_64) $(CONSOLE_IMAGE_X86_64) $(SHELL_IMAGE_X86_64) $(SHARED_IMAGE_X86_64) $(NOTIFIER_IMAGE_X86_64) $(DEVICE_MANAGER_IMAGE_X86_64) $(EXECSTRESS_IMAGE_X86_64) $(DISPLAY_IMAGE_X86_64) $(INPUT_IMAGE_X86_64) $(TERMINAL_IMAGE_X86_64)

initrd-image-x86_64: $(INITRD_IMAGE_X86_64)

# x86_64 user images use a dedicated small-code-model target and linker script.
# Only the serial init/shell dependency set is built until the x86_64 visual
# services are ported.
define build_x86_64_user
out/x86_64/$(1).elf: target/sysroot/x86_64-user-funos/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/$(2)/Cargo.toml user/$(2)/src/main.rs
	@mkdir -p out/x86_64 target/build/user-$(2)-x86_64
	@set -eu; \
	    cd $(ROOT)/user/$(2) && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_FUNOS_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-funos.json \
	        --target-dir $(ROOT)/target/build/user-$(2)-x86_64; \
	    cp $(ROOT)/target/build/user-$(2)-x86_64/x86_64-user-funos/release/$(3) $(ROOT)/out/x86_64/$(1).elf
endef
$(eval $(call build_x86_64_user,init,init,funos-init))
$(eval $(call build_x86_64_user,child,child,funos-child))
$(eval $(call build_x86_64_user,console,console-service,funos-console-service))
$(eval $(call build_x86_64_user,shell,shell,funos-shell))
$(eval $(call build_x86_64_user,shared,shared,funos-shared))
$(eval $(call build_x86_64_user,notifier,notifier,funos-notifier))
$(eval $(call build_x86_64_user,device-manager,device-manager,funos-device-manager))
$(eval $(call build_x86_64_user,execstress,execstress,funos-execstress))

$(DISPLAY_IMAGE_X86_64): target/sysroot/x86_64-user-funos/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/display/Cargo.toml user/display/src/main.rs
	@mkdir -p out/x86_64 target/build/user-display-x86_64
	@set -eu; \
	    cd $(ROOT)/user/display && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_FUNOS_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-funos.json \
	        --target-dir $(ROOT)/target/build/user-display-x86_64; \
	    cp $(ROOT)/target/build/user-display-x86_64/x86_64-user-funos/release/funos-display-service $(ROOT)/out/x86_64/display.elf

$(INPUT_IMAGE_X86_64): target/sysroot/x86_64-user-funos/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/input/Cargo.toml user/input/src/main.rs
	@mkdir -p out/x86_64 target/build/user-input-x86_64
	@set -eu; \
	    cd $(ROOT)/user/input && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_FUNOS_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-funos.json \
	        --target-dir $(ROOT)/target/build/user-input-x86_64; \
	    cp $(ROOT)/target/build/user-input-x86_64/x86_64-user-funos/release/funos-input-service $(ROOT)/out/x86_64/input.elf

$(TERMINAL_IMAGE_X86_64): target/sysroot/x86_64-user-funos/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/terminal/Cargo.toml user/terminal/src/main.rs user/terminal/src/font8x16.rs
	@mkdir -p out/x86_64 target/build/user-terminal-x86_64
	@set -eu; \
	    cd $(ROOT)/user/terminal && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_FUNOS_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-funos.json \
	        --target-dir $(ROOT)/target/build/user-terminal-x86_64; \
	    cp $(ROOT)/target/build/user-terminal-x86_64/x86_64-user-funos/release/funos-terminal-service $(ROOT)/out/x86_64/terminal.elf

$(INITRD_IMAGE_X86_64): $(INIT_IMAGE_X86_64) $(CHILD_IMAGE_X86_64) $(CONSOLE_IMAGE_X86_64) $(SHELL_IMAGE_X86_64) $(SHARED_IMAGE_X86_64) $(NOTIFIER_IMAGE_X86_64) $(DEVICE_MANAGER_IMAGE_X86_64) $(EXECSTRESS_IMAGE_X86_64) $(DISPLAY_IMAGE_X86_64) $(INPUT_IMAGE_X86_64) $(TERMINAL_IMAGE_X86_64) tools/make_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/x86_64/initrd.img \
	        init=$(ROOT)/out/x86_64/init.elf child=$(ROOT)/out/x86_64/child.elf \
	        console=$(ROOT)/out/x86_64/console.elf shell=$(ROOT)/out/x86_64/shell.elf \
	        shared=$(ROOT)/out/x86_64/shared.elf notifier=$(ROOT)/out/x86_64/notifier.elf \
	        device-manager=$(ROOT)/out/x86_64/device-manager.elf \
	        execstress=$(ROOT)/out/x86_64/execstress.elf \
	        display=$(ROOT)/out/x86_64/display.elf input=$(ROOT)/out/x86_64/input.elf \
	        terminal=$(ROOT)/out/x86_64/terminal.elf

h3-smoke-build: target/sysroot/arm32-funos/.stamp targets/arm32.ld
	@mkdir -p out/arm32 target/build/arm32-h3
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm32-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm32.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM32_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features board-h3 --target targets/arm32-funos.json \
	        -p funos-kernel --target-dir target/build/arm32-h3; \
	    cp target/build/arm32-h3/arm32-funos/release/funos-kernel out/arm32/funos-kernel-h3

h3-smoke: h3-smoke-build
	@$(PYTHON) tools/qemu.py --target arm32-h3 --kernel out/arm32/funos-kernel-h3 \
	        --smoke --timeout 10 --expect "funos: arch=arm32 protocol=unknown" \
	        --expect "funos: memory_regions=2 usable_bytes=1071644672 modules=0" \
	        --expect "funos: cpus=1 start=unknown" \
	        --expect "funos: boot OK" --expect "funos: mmu=wx" \
	        --expect "funos: smp online=1 boot=0"

init-smoke-build-x86_64: build-x86_64 $(INITRD_IMAGE_X86_64)
	@mkdir -p out/x86_64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/x86_64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features init-smoke \
	        --target targets/x86_64-funos.json -p funos-kernel \
	        --target-dir target/build/x86_64-init; \
	    cp target/build/x86_64-init/x86_64-funos/release/funos-kernel out/x86_64/funos-kernel-init-smoke

init-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --initrd out/x86_64/initrd.img --timeout 30 \
	        --expect "funos: capability self-test ok" \
	        --expect "funos: ipc self-test ok" --expect "funos: vm self-test ok" \
	        --expect "funos: capability-transfer self-test ok" \
	        --expect "funos: device self-test ok" \
	        --expect "funos: dma self-test ok" \
	        --expect "funos: process self-test ok" \
	        --expect "funos: shared-memory self-test ok" --expect "funos: init starting" \
	        --expect "funos-init: hello" --expect "funos-init: shared memory ok" \
	        --expect "funos-init: spawned child" \
	        --expect "funos-init: notification wait ok" \
	        --expect "funos-init: capability transfer ok" \
	        --expect "funos-init: device manager started" \
	        --expect "funos-dmanager: ready" \
	        --expect "funos-init: device probe done" \
	        --expect "funos-init: dma buffer mapping ok" \
	        --expect "funos-init: surface mapping ok" \
	        --expect "funos-child: hello" --expect "funos-init: child exit=7" \
	        --expect "funos: task exit code=7" \
	        --expect "funos-init: services started" \
	        --expect "funos-console: ready" --expect "funos-shell: ready" \
	        --expect "funos> "

shell-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --initrd out/x86_64/initrd.img --script tools/shell-smoke.json \
	        --timeout 15 \
	        --expect "funos: boot OK" --expect "funos: init starting" \
	        --expect "funos-init: hello" --expect "funos-init: spawned child" \
	        --expect "funos-child: hello" --expect "funos-init: child exit=7" \
	        --expect "funos-init: services started" --expect "funos-console: ready" \
	        --expect "funos-shell: ready" \
	        --expect "commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "hello-shell" --expect "exit 7" \
	        --expect "funos-shell: bye" --expect "funos-init: shell exit=42" \
	        --expect "funos: task exit code=42" --expect "funos: task exit code=0"

m4a-probe-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 20 \
	        --expect "funos: devices=2 virtio_mmio=0" \
	        --expect "funos-init: gpu device found" \
	        --expect "funos-init: input device found" \
	        --expect "funos-init: device irq path ok" \
	        --expect "funos-init: dma buffer mapping ok" \
	        --expect "funos-init: surface mapping ok" \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started" \
	        --expect "funos-display: start" \
	        --expect "funos-display: virtio pci ok" \
	        --expect "funos-display: irq ok" \
	        --expect "funos-display: test pattern ready" \
	        --expect "funos-display: surface shared" \
	        --expect "funos-input: start" \
	        --expect "funos-input: virtio pci ok" \
	        --expect "funos-input: ready" \
	        --expect "funos-terminal: start" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out funos-shell: ready"

m4a-display-smoke-x86_64: init-smoke-build-x86_64
	@rm -f out/x86_64/display.ppm
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --gpu-only --initrd out/x86_64/initrd.img --timeout 20 \
	        --expect "funos-init: gpu device found" \
	        --expect "funos-init: device irq path ok" \
	        --expect "funos-init: display started" \
	        --expect "funos-display: start" \
	        --expect "funos-display: virtio pci ok" \
	        --expect "funos-display: queue ok" \
	        --expect "funos-display: irq ok" \
	        --expect "funos-display: display info 640x480" \
	        --expect "funos-display: resource ok" \
	        --expect "funos-display: backing ok" \
	        --expect "funos-display: scanout ok" \
	        --expect "funos-display: transfer ok" \
	        --expect "funos-display: flush ok" \
	        --expect "funos-display: test pattern ready" \
	        --qmp-screendump out/x86_64/display.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 10,10,ff0000 \
	        --expect-pixel 630,10,00ff00 \
	        --expect-pixel 10,470,0000ff \
	        --expect-pixel 630,470,ffffff

m4a-input-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 20 \
	        --script tools/input-smoke.json \
	        --expect "funos-init: input device found" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started" \
	        --expect "funos-input: start" \
	        --expect "funos-input: virtio pci ok" \
	        --expect "funos-input: queue ok" \
	        --expect "funos-input: ready" \
	        --expect "funos-input: irq ok" \
	        --expect "funos-input: key type=1 code=30 value=1" \
	        --expect "funos-input: key type=1 code=30 value=0"

m4a-terminal-smoke-x86_64: init-smoke-build-x86_64
	@rm -f out/x86_64/terminal.ppm
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 30 \
	        --script tools/terminal-smoke.json \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started" \
	        --expect "funos-terminal: start" \
	        --expect "funos-terminal: surface 640x480" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out funos-shell: ready" \
	        --expect "funos-terminal: out funos> help" \
	        --expect "funos-terminal: out commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "funos-terminal: out funos> echo hi" \
	        --expect "funos-terminal: out hi" \
	        --expect "funos-terminal: out funos> echo Hello, World!" \
	        --expect "funos-terminal: out Hello, World!" \
	        --require-regex '(?s)(?:.*funos-terminal: prompt){4}' \
	        --qmp-screendump out/x86_64/terminal.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 2,0,ffffff \
	        --expect-pixel 630,470,000000

initrd-image-arm64: $(INITRD_IMAGE_ARM64)

$(INIT_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/init/Cargo.toml user/init/src/main.rs
	@mkdir -p out/arm64 target/build/user-init-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/init && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-init-arm64; \
	    cp $(ROOT)/target/build/user-init-arm64/arm64-funos/release/funos-init $(ROOT)/out/arm64/init.elf

$(INIT_DESKTOP_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/init/Cargo.toml user/init/src/main.rs
	@mkdir -p out/arm64 target/build/user-init-desktop-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/init && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features desktop-ui --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-init-desktop-arm64; \
	    cp $(ROOT)/target/build/user-init-desktop-arm64/arm64-funos/release/funos-init $(ROOT)/out/arm64/init-desktop.elf

$(CHILD_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/child/Cargo.toml user/child/src/main.rs
	@mkdir -p out/arm64 target/build/user-child-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/child && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-child-arm64; \
	    cp $(ROOT)/target/build/user-child-arm64/arm64-funos/release/funos-child $(ROOT)/out/arm64/child.elf

$(CONSOLE_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/console-service/Cargo.toml user/console-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-console-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/console-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-console-arm64; \
	    cp $(ROOT)/target/build/user-console-arm64/arm64-funos/release/funos-console-service $(ROOT)/out/arm64/console.elf

$(SHELL_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/shell/Cargo.toml user/shell/src/main.rs
	@mkdir -p out/arm64 target/build/user-shell-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/shell && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-shell-arm64; \
	    cp $(ROOT)/target/build/user-shell-arm64/arm64-funos/release/funos-shell $(ROOT)/out/arm64/shell.elf

$(SHARED_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/shared/Cargo.toml user/shared/src/main.rs
	@mkdir -p out/arm64 target/build/user-shared-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/shared && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-shared-arm64; \
	    cp $(ROOT)/target/build/user-shared-arm64/arm64-funos/release/funos-shared $(ROOT)/out/arm64/shared.elf

$(NOTIFIER_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/notifier/Cargo.toml user/notifier/src/main.rs
	@mkdir -p out/arm64 target/build/user-notifier-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/notifier && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-notifier-arm64; \
	    cp $(ROOT)/target/build/user-notifier-arm64/arm64-funos/release/funos-notifier $(ROOT)/out/arm64/notifier.elf

$(EXECSTRESS_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/execstress/Cargo.toml user/execstress/src/main.rs
	@mkdir -p out/arm64 target/build/user-execstress-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/execstress && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-execstress-arm64; \
	    cp $(ROOT)/target/build/user-execstress-arm64/arm64-funos/release/funos-execstress $(ROOT)/out/arm64/execstress.elf

$(DISPLAY_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/display/Cargo.toml user/display/src/main.rs
	@mkdir -p out/arm64 target/build/user-display-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/display && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-display-arm64; \
	    cp $(ROOT)/target/build/user-display-arm64/arm64-funos/release/funos-display-service $(ROOT)/out/arm64/display.elf

$(INPUT_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/input/Cargo.toml user/input/src/main.rs
	@mkdir -p out/arm64 target/build/user-input-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/input && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-input-arm64; \
	    cp $(ROOT)/target/build/user-input-arm64/arm64-funos/release/funos-input-service $(ROOT)/out/arm64/input.elf

$(TERMINAL_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/terminal/Cargo.toml user/terminal/src/main.rs user/terminal/src/font8x16.rs
	@mkdir -p out/arm64 target/build/user-terminal-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/terminal && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-terminal-arm64; \
	    cp $(ROOT)/target/build/user-terminal-arm64/arm64-funos/release/funos-terminal-service $(ROOT)/out/arm64/terminal.elf

$(DESKTOP_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/terminal/Cargo.toml user/terminal/src/main.rs user/terminal/src/font8x16.rs
	@mkdir -p out/arm64 target/build/user-desktop-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/terminal && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features desktop --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-desktop-arm64; \
	    cp $(ROOT)/target/build/user-desktop-arm64/arm64-funos/release/funos-terminal-service $(ROOT)/out/arm64/desktop.elf

$(DEVICE_MANAGER_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/device-manager/Cargo.toml user/device-manager/src/main.rs
	@mkdir -p out/arm64 target/build/user-device-manager-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/device-manager && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-device-manager-arm64; \
	    cp $(ROOT)/target/build/user-device-manager-arm64/arm64-funos/release/funos-device-manager $(ROOT)/out/arm64/device-manager.elf

$(BLOCK_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/block-service/Cargo.toml user/block-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-block-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/block-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-block-arm64; \
	    cp $(ROOT)/target/build/user-block-arm64/arm64-funos/release/funos-block-service $(ROOT)/out/arm64/block.elf

$(FS_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/fs-service/Cargo.toml user/fs-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-fs-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/fs-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-fs-arm64; \
	    cp $(ROOT)/target/build/user-fs-arm64/arm64-funos/release/funos-fs-service $(ROOT)/out/arm64/fs.elf

$(NET_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/net-service/Cargo.toml user/net-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-net-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/net-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-net-arm64; \
	    cp $(ROOT)/target/build/user-net-arm64/arm64-funos/release/funos-net-service $(ROOT)/out/arm64/net.elf

$(AUDIO_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/audio-service/Cargo.toml user/audio-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-audio-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/audio-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-audio-arm64; \
	    cp $(ROOT)/target/build/user-audio-arm64/arm64-funos/release/funos-audio-service $(ROOT)/out/arm64/audio.elf

$(BLOCK_DISK_ARM64):
	@mkdir -p out/arm64
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/block.img","wb"); f.truncate(1048576); f.close()'

desktop-smoke: desktop-smoke-arm64

desktop-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@rm -f out/arm64/desktop.img out/arm64/desktop.ppm
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/desktop.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop.img \
	        --timeout 35 --script tools/desktop-smoke.json \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: desktop started" \
	        --expect "funos-fs: mounted" \
	        --expect "funos-fs: ready" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out funos-shell: ready" \
	        --expect "funos-terminal: out saved" \
	        --expect "funos-terminal: out world" \
	        --expect "funos-terminal: out hello" \
	        --qmp-screendump out/arm64/desktop.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 320,10,16212f \
	        --expect-pixel 320,460,10161f \
	        --expect-pixel 500,50,22364f \
	        --expect-pixel 600,300,000000

desktop-mouse-smoke: desktop-mouse-smoke-arm64

desktop-mouse-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@rm -f out/arm64/desktop-mouse.img out/arm64/desktop-mouse.ppm
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/desktop-mouse.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --mouse --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop-mouse.img \
	        --timeout 35 --script tools/desktop-mouse-smoke.json \
	        --expect "funos-init: input device found" \
	        --expect "funos-init: second input device found" \
	        --expect "funos-init: pointer input started" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out mouse" \
	        --expect "funos-terminal: out funos-sh: ready" \
	        --qmp-screendump out/arm64/desktop-mouse.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 320,10,16212f \
	        --expect-pixel 320,460,10161f \
	        --expect-pixel 500,50,22364f \
	        --expect-pixel 600,300,000000

desktop-posix-smoke: desktop-posix-smoke-arm64

desktop-posix-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@rm -f out/arm64/desktop-posix.img
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/desktop-posix.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop-posix.img \
	        --timeout 35 --script tools/desktop-posix-smoke.json \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: desktop started" \
	        --expect "funos-fs: mounted" \
	        --expect "funos-fs: ready" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out funos-shell: ready" \
	        --expect "funos-terminal: out funos> posix" \
	        --expect "funos-terminal: out funos-sh: ready" \
	        --expect "funos-terminal: out funos-sh> /" \
	        --expect "funos-args: 3 echoargs one two" \
	        --expect "funos: task exit code=0"

desktop-demo: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@mkdir -p out/arm64
	@if [ ! -f out/arm64/desktop-demo.img ]; then $(PYTHON) -c 'f=open("$(ROOT)/out/arm64/desktop-demo.img","wb"); f.truncate(1048576); f.close()'; fi
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop-demo.img --visual --mouse --interactive

m4c-audio-smoke: m4c-audio-smoke-arm64

m4c-audio-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/audio-tone.wav
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --audio --audio-backend 'wav,path=out/arm64/audio-tone.wav' --timeout 25 \
	        --expect "funos-init: audio device found" \
	        --expect "funos-init: audio started" \
	        --expect "funos-audio: start" \
	        --expect "funos-audio: virtio mmio ok" \
	        --expect "funos-audio: streams 2" \
	        --expect "funos-audio: queues ok" \
	        --expect "funos-audio: params ok" \
	        --expect "funos-audio: prepare ok" \
	        --expect "funos-audio: start ok" \
	        --expect "funos-audio: tone ok" \
	        --expect "funos-audio: stop ok" \
	        --expect "funos-audio: release ok" \
	        --expect "funos-audio: ready"
	@$(PYTHON) -c 'import wave,struct; w=wave.open("$(ROOT)/out/arm64/audio-tone.wav","rb"); assert w.getnchannels()==2 and w.getsampwidth()==2, (w.getnchannels(),w.getsampwidth()); data=w.readframes(w.getnframes()); samples=struct.unpack("<%dh" % (len(data)//2), data); assert w.getnframes()>10000 and max(samples)>1000 and min(samples)<-1000, (w.getnframes(),min(samples),max(samples)); print("funos-audio: wav host verify ok", w.getnframes(), "frames")'

m4c-audio-demo: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --initrd out/arm64/initrd.img --audio --audio-backend $(AUDIO_BACKEND) --interactive

m4c-net-smoke: m4c-net-smoke-arm64

m4c-net-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --net --timeout 20 \
	        --expect "funos-init: net device found" \
	        --expect "funos-init: net started" \
	        --expect "funos-net: start" \
	        --expect "funos-net: virtio mmio ok" \
	        --expect "funos-net: rx/tx queues ok" \
	        --expect "funos-net: mac " \
	        --expect "funos-net: arp ok" \
	        --expect "funos-net: icmp ok" \
	        --expect "funos-net: io ok"

m4b-fs-demo: init-smoke-build-arm64
	@mkdir -p out/arm64
	@if [ ! -f out/arm64/fs-demo.img ]; then $(PYTHON) -c 'f=open("$(ROOT)/out/arm64/fs-demo.img","wb"); f.truncate(1048576); f.close()'; fi
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --initrd out/arm64/initrd.img --block out/arm64/fs-demo.img --visual --interactive

m4b-fs-smoke: m4b-fs-smoke-arm64

m4b-fs-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/block.img out/arm64/fs-terminal.ppm
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/block.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/block.img \
	        --timeout 35 --script tools/fs-terminal-smoke.json \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started" \
	        --expect "funos-fs: mounted" \
	        --expect "funos-fs: ready" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out funos-shell: ready" \
	        --expect "funos-terminal: out saved" \
	        --expect "funos-terminal: out world" \
	        --expect "funos-terminal: out hello" \
	        --qmp-screendump out/arm64/fs-terminal.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 2,0,ffffff \
	        --expect-pixel 630,470,000000
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/block.img \
	        --timeout 35 --script tools/fs-terminal-reboot.json \
	        --expect "funos-fs: mounted" \
	        --expect "funos-terminal: out funos-shell: ready" \
	        --expect "funos-terminal: out world" \
	        --expect "funos-terminal: out hello"
	@$(PYTHON) -c 'd=open("$(ROOT)/out/arm64/block.img","rb").read(); assert d[0:8] == b"FUNOFS02", d[0:8]; assert b"world\n" in d; print("funos-fs: host image verify ok")'

m4b-block-smoke: m4b-block-smoke-arm64

m4b-block-smoke-arm64: init-smoke-build-arm64 $(BLOCK_DISK_ARM64)
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/block.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/block.img \
	        --timeout 20 --expect "funos-init: block device found" \
	        --expect "funos-init: block started" \
	        --expect "funos-block: start" \
	        --expect "funos-block: virtio mmio ok" \
	        --expect "funos-block: queue ok" \
	        --expect "funos-block: capacity 2048" \
	        --expect "funos-block: write ok" \
	        --expect "funos-block: read ok" \
	        --expect "funos-block: io ok" \
	        --expect "funos-block: ready"
	@$(PYTHON) -c 'off=2047*512; d=open("$(ROOT)/out/arm64/block.img","rb").read(off+16); exp=bytes(((i & 0xff) ^ 0x5a) for i in range(16)); assert d[off:off+16] == exp, d[off:off+16].hex(); print("funos-block: host image verify ok")'

$(POSIX_UTIL_ELF): tools/funos-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/posix/include/fcntl.h user/posix/include/dirent.h user/posix/include/sys/stat.h user/posix/examples/u.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@FUNOS_LD=$(RUST_LD) $(ROOT)/tools/funos-cc -o $@ user/posix/examples/u.c

$(POSIX_SHELL_ELF): tools/funos-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/fcntl.h user/posix/include/dirent.h user/posix/include/funos.h user/posix/include/string.h user/posix/examples/sh.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@FUNOS_LD=$(RUST_LD) $(ROOT)/tools/funos-cc -o $@ user/posix/examples/sh.c

$(POSIX_DIR_ELF): tools/funos-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/fcntl.h user/posix/include/sys/stat.h user/posix/examples/dir.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@FUNOS_LD=$(RUST_LD) $(ROOT)/tools/funos-cc -o $@ user/posix/examples/dir.c

$(POSIX_STDIN_ELF): tools/funos-cc user/posix/libc.c user/posix/include/unistd.h user/posix/examples/stdin.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@FUNOS_LD=$(RUST_LD) $(ROOT)/tools/funos-cc -o $@ user/posix/examples/stdin.c

$(POSIX_CFILE_ELF): tools/funos-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/fcntl.h user/posix/examples/file.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@FUNOS_LD=$(RUST_LD) $(ROOT)/tools/funos-cc -o $@ user/posix/examples/file.c

$(POSIX_SERVICE_IMAGE_ARM64): target/sysroot/arm64-funos/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/posix-service/Cargo.toml user/posix-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-posix-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/posix-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-funos.json \
	        --target-dir $(ROOT)/target/build/user-posix-arm64; \
	    cp $(ROOT)/target/build/user-posix-arm64/arm64-funos/release/funos-posix-service $(ROOT)/out/arm64/posix.elf

$(POSIX_HELLO_ELF): tools/funos-cc user/posix/libc.c user/posix/include/unistd.h user/posix/examples/hello.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@FUNOS_LD=$(RUST_LD) $(ROOT)/tools/funos-cc -o $@ user/posix/examples/hello.c

$(INITRD_IMAGE_ARM64): $(INIT_IMAGE_ARM64) $(CHILD_IMAGE_ARM64) $(CONSOLE_IMAGE_ARM64) $(SHELL_IMAGE_ARM64) $(SHARED_IMAGE_ARM64) $(NOTIFIER_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64) $(EXECSTRESS_IMAGE_ARM64) $(DISPLAY_IMAGE_ARM64) $(INPUT_IMAGE_ARM64) $(TERMINAL_IMAGE_ARM64) $(POSIX_HELLO_ELF) $(POSIX_CFILE_ELF) $(POSIX_STDIN_ELF) $(POSIX_DIR_ELF) $(POSIX_SHELL_ELF) $(POSIX_UTIL_ELF) $(POSIX_HELLO_ELF) $(POSIX_CFILE_ELF) $(POSIX_STDIN_ELF) $(POSIX_SERVICE_IMAGE_ARM64) tools/make_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/arm64/initrd.img \
	        init=$(ROOT)/out/arm64/init.elf child=$(ROOT)/out/arm64/child.elf \
	        console=$(ROOT)/out/arm64/console.elf shell=$(ROOT)/out/arm64/shell.elf \
	        shared=$(ROOT)/out/arm64/shared.elf notifier=$(ROOT)/out/arm64/notifier.elf \
	        device-manager=$(ROOT)/out/arm64/device-manager.elf block=$(ROOT)/out/arm64/block.elf \
	        fs=$(ROOT)/out/arm64/fs.elf net=$(ROOT)/out/arm64/net.elf \
	        audio=$(ROOT)/out/arm64/audio.elf \
	        execstress=$(ROOT)/out/arm64/execstress.elf display=$(ROOT)/out/arm64/display.elf \
	        input=$(ROOT)/out/arm64/input.elf terminal=$(ROOT)/out/arm64/terminal.elf \
	        hello=$(ROOT)/out/arm64/hello.elf cfiletest=$(ROOT)/out/arm64/cfiletest.elf \
	        stdintest=$(ROOT)/out/arm64/stdintest.elf dirtest=$(ROOT)/out/arm64/dirtest.elf \
	        sh=$(ROOT)/out/arm64/sh.elf u=$(ROOT)/out/arm64/u.elf posix=$(ROOT)/out/arm64/posix.elf

$(H618_INITRD): $(INIT_IMAGE_ARM64) $(CHILD_IMAGE_ARM64) $(CONSOLE_IMAGE_ARM64) $(SHELL_IMAGE_ARM64) $(SHARED_IMAGE_ARM64) $(NOTIFIER_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64) $(EXECSTRESS_IMAGE_ARM64) $(DISPLAY_IMAGE_ARM64) $(INPUT_IMAGE_ARM64) $(TERMINAL_IMAGE_ARM64) $(POSIX_HELLO_ELF) $(POSIX_SHELL_ELF) $(POSIX_UTIL_ELF) $(POSIX_SERVICE_IMAGE_ARM64) tools/make_initrd.py
	@mkdir -p $(H618_DIR)
	@$(PYTHON) tools/make_initrd.py --output $(H618_INITRD) \
	        init=$(ROOT)/out/arm64/init.elf child=$(ROOT)/out/arm64/child.elf \
	        console=$(ROOT)/out/arm64/console.elf shell=$(ROOT)/out/arm64/shell.elf \
	        shared=$(ROOT)/out/arm64/shared.elf notifier=$(ROOT)/out/arm64/notifier.elf \
	        device-manager=$(ROOT)/out/arm64/device-manager.elf block=$(ROOT)/out/arm64/block.elf \
	        fs=$(ROOT)/out/arm64/fs.elf net=$(ROOT)/out/arm64/net.elf \
	        audio=$(ROOT)/out/arm64/audio.elf execstress=$(ROOT)/out/arm64/execstress.elf \
	        display=$(ROOT)/out/arm64/display.elf input=$(ROOT)/out/arm64/input.elf \
	        terminal=$(ROOT)/out/arm64/terminal.elf hello=$(ROOT)/out/arm64/hello.elf \
	        sh=$(ROOT)/out/arm64/sh.elf u=$(ROOT)/out/arm64/u.elf posix=$(ROOT)/out/arm64/posix.elf

$(INITRD_DESKTOP_IMAGE_ARM64): $(INIT_DESKTOP_IMAGE_ARM64) $(CHILD_IMAGE_ARM64) $(CONSOLE_IMAGE_ARM64) $(SHELL_IMAGE_ARM64) $(SHARED_IMAGE_ARM64) $(NOTIFIER_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64) $(EXECSTRESS_IMAGE_ARM64) $(DISPLAY_IMAGE_ARM64) $(INPUT_IMAGE_ARM64) $(TERMINAL_IMAGE_ARM64) $(DESKTOP_IMAGE_ARM64) $(POSIX_HELLO_ELF) $(POSIX_CFILE_ELF) $(POSIX_STDIN_ELF) $(POSIX_DIR_ELF) $(POSIX_SHELL_ELF) $(POSIX_UTIL_ELF) $(POSIX_SERVICE_IMAGE_ARM64) tools/make_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/arm64/initrd-desktop.img \
	        init=$(ROOT)/out/arm64/init-desktop.elf child=$(ROOT)/out/arm64/child.elf \
	        console=$(ROOT)/out/arm64/console.elf shell=$(ROOT)/out/arm64/shell.elf \
	        shared=$(ROOT)/out/arm64/shared.elf notifier=$(ROOT)/out/arm64/notifier.elf \
	        device-manager=$(ROOT)/out/arm64/device-manager.elf block=$(ROOT)/out/arm64/block.elf \
	        fs=$(ROOT)/out/arm64/fs.elf net=$(ROOT)/out/arm64/net.elf \
	        audio=$(ROOT)/out/arm64/audio.elf execstress=$(ROOT)/out/arm64/execstress.elf \
	        display=$(ROOT)/out/arm64/display.elf input=$(ROOT)/out/arm64/input.elf \
	        terminal=$(ROOT)/out/arm64/terminal.elf desktop=$(ROOT)/out/arm64/desktop.elf \
	        hello=$(ROOT)/out/arm64/hello.elf cfiletest=$(ROOT)/out/arm64/cfiletest.elf \
	        stdintest=$(ROOT)/out/arm64/stdintest.elf dirtest=$(ROOT)/out/arm64/dirtest.elf \
	        sh=$(ROOT)/out/arm64/sh.elf u=$(ROOT)/out/arm64/u.elf posix=$(ROOT)/out/arm64/posix.elf

initrd-desktop: initrd-desktop-image-arm64

initrd-desktop-image-arm64: $(INITRD_DESKTOP_IMAGE_ARM64)

h618-build: target/sysroot/arm64-funos/.stamp targets/arm64.ld
	@mkdir -p $(H618_DIR)
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features board-h618 --target $(ROOT)/targets/arm64-funos.json \
	        -p funos-kernel --target-dir $(ROOT)/target/build/h618; \
	    cp target/build/h618/arm64-funos/release/funos-kernel $(H618_DIR)/funos.elf
	@$(PYTHON) tools/h618/elf_to_bin.py --input $(H618_DIR)/funos.elf --output $(H618_DIR)/funos.bin
	@for size in 1g 2g 4g; do \
	    $(DTC) -I dts -O dtb -o $(H618_DIR)/funos-h618-$$size.dtb -i tools/h618 tools/h618/funos-h618-$$size.dts; \
	done
	@cp tools/h618/boot.cmd $(H618_DIR)/boot.cmd
	@cp tools/h618/boot.scr $(H618_DIR)/boot.scr

h618-serial-build: target/sysroot/arm64-funos/.stamp targets/arm64.ld $(H618_INITRD)
	@mkdir -p $(H618_DIR) $(H618_SERIAL_DTB_DIR)
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features board-h618,init-smoke --target $(ROOT)/targets/arm64-funos.json \
	        -p funos-kernel --target-dir $(ROOT)/target/build/h618-init; \
	    cp target/build/h618-init/arm64-funos/release/funos-kernel $(H618_SERIAL_KERNEL_ELF)
	@$(PYTHON) tools/h618/elf_to_bin.py --input $(H618_SERIAL_KERNEL_ELF) --output $(H618_SERIAL_KERNEL_BIN)
	@$(PYTHON) -c 'src=open("$(H618_INITRD)","rb").read(); assert len(src)<=0x40000; open("$(H618_SERIAL_INITRD)","wb").write(src+b"\0"*(0x40000-len(src)))'
	@for size in 1g 2g 4g; do \
	    $(DTC) -I dts -O dtb -o $(H618_SERIAL_DTB_DIR)/funos-h618-$$size.dtb -i tools/h618 tools/h618/funos-h618-serial-$$size.dts; \
	done
	@cp tools/h618/boot-serial.cmd $(H618_SERIAL_BOOT_CMD)
	@cp tools/h618/boot-serial.scr $(H618_SERIAL_BOOT_SCR)

h618-serial-check: h618-serial-build
	@$(PYTHON) tools/h618/check_serial.py --elf $(H618_SERIAL_KERNEL_ELF) --bin $(H618_SERIAL_KERNEL_BIN) \
	        --dtb-dir $(H618_SERIAL_DTB_DIR) --initrd $(H618_SERIAL_INITRD) \
	        --boot $(H618_SERIAL_BOOT_CMD) --bootscr $(H618_SERIAL_BOOT_SCR)

h618-serial-sd: h618-serial-check h618-firmware
	@$(PYTHON) tools/h618/make_sd_image.py --uboot out/h618/firmware/u-boot-sunxi-with-spl.bin \
	        --kernel $(H618_SERIAL_KERNEL_BIN) --dtb-dir $(H618_SERIAL_DTB_DIR) \
	        --bootscr $(H618_SERIAL_BOOT_SCR) --initrd $(H618_SERIAL_INITRD) \
	        --output out/h618/funos-h618-serial-sd.img

h618-sd: h618-check h618-firmware
	@$(PYTHON) tools/h618/make_sd_image.py --uboot out/h618/firmware/u-boot-sunxi-with-spl.bin \
	        --kernel out/h618/funos.bin --dtb-dir out/h618 --bootscr out/h618/boot.scr \
	        --output out/h618/funos-h618-sd.img

h618-firmware:
	@H618_FIRMWARE_WORK=$(ROOT)/target/h618/firmware $(ROOT)/tools/h618/build_firmware.sh

h618-check: h618-build
	@$(PYTHON) tools/h618/check_artifacts.py --elf $(H618_KERNEL_ELF) --bin $(H618_KERNEL_BIN) \
	        --dtb-dir $(H618_DIR) --boot $(H618_DIR)/boot.cmd --bootscr $(H618_DIR)/boot.scr

m4a-probe-smoke: m4a-probe-smoke-arm64

m4a-probe-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --timeout 15 \
	        --expect "funos-init: device probe done" \
	        --expect "funos-init: gpu device found" \
	        --expect "funos-init: input device found" \
	        --expect "funos-init: device irq path ok" \
	        --expect "funos-init: dma buffer mapping ok" \
	        --expect "funos-init: surface mapping ok" \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started"

m4a-display-smoke: m4a-display-smoke-arm64

m4a-display-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/display.ppm
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --gpu-only --initrd out/arm64/initrd.img --timeout 20 \
	        --expect "funos-init: gpu device found" \
	        --expect "funos-init: display started" \
	        --expect "funos-display: start" \
	        --expect "funos-display: virtio mmio ok" \
	        --expect "funos-display: queue ok" \
	        --expect "funos-display: irq ok" \
	        --expect "funos-display: display info 640x480" \
	        --expect "funos-display: resource ok" \
	        --expect "funos-display: backing ok" \
	        --expect "funos-display: scanout ok" \
	        --expect "funos-display: transfer ok" \
	        --expect "funos-display: flush ok" \
	        --expect "funos-display: test pattern ready" \
	        --qmp-screendump out/arm64/display.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 10,10,ff0000 \
	        --expect-pixel 630,10,00ff00 \
	        --expect-pixel 10,470,0000ff \
	        --expect-pixel 630,470,ffffff

m4a-input-smoke: m4a-input-smoke-arm64

m4a-input-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --timeout 20 \
	        --script tools/input-smoke.json \
	        --expect "funos-init: input device found" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started" \
	        --expect "funos-input: start" \
	        --expect "funos-input: virtio mmio ok" \
	        --expect "funos-input: queue ok" \
	        --expect "funos-input: ready" \
	        --expect "funos-input: irq ok" \
	        --expect "funos-input: key type=1 code=30 value=1" \
	        --expect "funos-input: key type=1 code=30 value=0"

m4a-terminal-smoke: m4a-terminal-smoke-arm64

m4a-terminal-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/terminal.ppm
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --timeout 30 \
	        --script tools/terminal-smoke.json \
	        --expect "funos-init: display started" \
	        --expect "funos-init: input started" \
	        --expect "funos-init: terminal started" \
	        --expect "funos-terminal: start" \
	        --expect "funos-terminal: surface 640x480" \
	        --expect "funos-terminal: ready" \
	        --expect "funos-terminal: out funos-shell: ready" \
	        --expect "funos-terminal: out funos> help" \
	        --expect "funos-terminal: out commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "funos-terminal: out funos> echo hi" \
	        --expect "funos-terminal: out hi" \
	        --expect "funos-terminal: out funos> echo Hello, World!" \
	        --expect "funos-terminal: out Hello, World!" \
	        --require-regex '(?s)(?:.*funos-terminal: prompt){4}' \
	        --qmp-screendump out/arm64/terminal.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 2,0,ffffff \
	        --expect-pixel 630,470,000000

init-smoke: init-smoke-arm64

init-smoke-build-arm64: build-arm64 $(INITRD_IMAGE_ARM64)
	@mkdir -p out/arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features init-smoke \
	        --target targets/arm64-funos.json -p funos-kernel \
	        --target-dir target/build/arm64-init; \
	    cp target/build/arm64-init/arm64-funos/release/funos-kernel out/arm64/funos-kernel-init-smoke

init-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img \
	        --expect "funos: capability self-test ok" \
	        --expect "funos: ipc self-test ok" --expect "funos: vm self-test ok" \
	        --expect "funos: capability-transfer self-test ok" \
	        --expect "funos: device self-test ok" \
	        --expect "funos: dma self-test ok" \
	        --expect "funos: device irq self-test ok" \
	        --expect "funos: process self-test ok" \
	        --expect "funos: shared-memory self-test ok" --expect "funos: init starting" \
	        --expect "funos-init: hello" --expect "funos-init: shared memory ok" \
	        --expect "funos-init: spawned child" \
	        --expect "funos-init: notification wait ok" \
	        --expect "funos-init: capability transfer ok" \
	        --expect "funos-init: device manager started" \
	        --expect "funos-dmanager: ready" \
	        --expect "funos-init: device probe done" \
	        --expect "funos-init: device irq path ok" \
	        --expect "funos-init: dma buffer mapping ok" \
	        --expect "funos-init: surface mapping ok" \
	        --expect "funos-child: hello" --expect "funos-init: child exit=7" \
	        --expect "funos: task exit code=7" \
	        --expect "funos-init: services started" \
	        --expect "funos-console: ready" --expect "funos-shell: ready" \
	        --expect "funos> "

shell-smoke: shell-smoke-arm64

shell-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/shell-smoke.json \
	        --timeout 15 \
	        --expect "funos: boot OK" --expect "funos: init starting" \
	        --expect "funos-init: hello" --expect "funos-init: spawned child" \
	        --expect "funos-child: hello" --expect "funos-init: child exit=7" \
	        --expect "funos-init: services started" --expect "funos-console: ready" \
	        --expect "funos-shell: ready" \
	        --expect "commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "hello-shell" --expect "exit 7" \
	        --expect "funos-shell: bye" --expect "funos-init: shell exit=42" \
	        --expect "funos: task exit code=42" --expect "funos: task exit code=0"

posix-hello-build: $(POSIX_HELLO_ELF)
	@echo "posix-hello: built $(POSIX_HELLO_ELF)"

posix-hello-smoke: posix-hello-smoke-arm64

posix-hello-smoke-arm64: init-smoke-build-arm64 $(POSIX_HELLO_ELF)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/posix-hello-smoke.json \
	        --timeout 15 \
	        --expect "funos: boot OK" --expect "funos-init: services started" \
	        --expect "funos-console: ready" --expect "funos-shell: ready" \
	        --expect "funos-hello: hello from C" --expect "exit 0"

posix-file-build: $(POSIX_CFILE_ELF)
	@echo "posix-file: built $(POSIX_CFILE_ELF)"

posix-file-smoke: posix-file-smoke-arm64

posix-file-smoke-arm64: init-smoke-build-arm64 $(POSIX_CFILE_ELF)
	@rm -f out/arm64/posix-file.img
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/posix-file.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-file.img \
	        --timeout 20 --script tools/posix-file-smoke.json \
	        --expect "funos-fs: mounted" --expect "funos-fs: ready" \
	        --expect "funos-console: ready" --expect "funos-shell: ready" \
	        --expect "funos-cfile: read: funos-cfile: written from C" --expect "exit 0"
	@$(PYTHON) -c 'd=open("$(ROOT)/out/arm64/posix-file.img","rb").read(); assert d[0:8] == b"FUNOFS02", d[0:8]; assert b"written from C\n" in d; print("funos-cfile: host image verify ok")'

posix-stdin-smoke: posix-stdin-smoke-arm64

posix-stdin-smoke-arm64: init-smoke-build-arm64 $(POSIX_STDIN_ELF)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/posix-stdin-smoke.json \
	        --timeout 15 \
	        --expect "funos-console: ready" --expect "funos-shell: ready" \
	        --expect "funos-stdin: ready" --expect "funos-stdin: got: hello from stdin" \
	        --expect "exit 0"

posix-dir-smoke: posix-dir-smoke-arm64

posix-dir-smoke-arm64: init-smoke-build-arm64 $(POSIX_DIR_ELF)
	@rm -f out/arm64/posix-dir.img
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/posix-dir.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-dir.img \
	        --timeout 20 --script tools/posix-dir-smoke.json \
	        --expect "funos-fs: mounted" --expect "funos-posix: ready" \
	        --expect "funos-shell: ready" --expect "funos-dir: cwd /cdir" \
	        --expect "funos-dir: ok" --expect "exit 0"

posix-shell-smoke: posix-shell-smoke-arm64

posix-shell-smoke-arm64: init-smoke-build-arm64 $(POSIX_SHELL_ELF)
	@rm -f out/arm64/posix-shell.img
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/posix-shell.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-shell.img \
	        --timeout 25 --script tools/posix-shell-smoke.json \
	        --expect "funos-posix: ready" --expect "funos-shell: ready" \
	        --expect "funos-sh: ready" --expect "funos-hello: hello from C" \
	        --expect "funos-args: 3 echoargs one two" \
	        --expect "funos-args: 3 echoargs exec ok" --expect "funos-exec: ok" \
	        --expect "funos-shmem: child wrote" --expect "funos-shmem: shared-ok" \
	        --expect "funos-fork: child marker=456" \
	        --expect "funos-fork: parent marker=123 status=7" \
	        --expect "funos-fork: cwd-ok" --expect "funos-fork: memory-ok" \
	        --expect "exit 0"

exec-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --initrd out/x86_64/initrd.img --script tools/exec-smoke.json \
	        --timeout 15 \
	        --expect "funos: boot OK" --expect "funos: init starting" \
	        --expect "funos-init: services started" --expect "funos-console: ready" \
	        --expect "funos-shell: ready" --expect "funos-child: hello" \
	        --expect "funos-init: shell exit=7" --expect "funos: task exit code=7" \
	        --expect "funos: task exit code=0"

m4a-terminal-scrollback-smoke: m4a-terminal-scrollback-smoke-arm64

m4a-terminal-scrollback-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --timeout 30 \
	        --script tools/scrollback-smoke.json \
	        --expect "funos-init: device manager started" \
	        --expect "funos-dmanager: ready" \
	        --expect "funos-terminal: out scroll-ready" \
	        --expect "funos-terminal: scrollback up" \
	        --expect "funos-terminal: scrollback down"

m4a-terminal-scrollback-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 30 \
	        --script tools/scrollback-smoke.json \
	        --expect "funos-init: device manager started" \
	        --expect "funos-dmanager: ready" \
	        --expect "funos-terminal: out scroll-ready" \
	        --expect "funos-terminal: scrollback up" \
	        --expect "funos-terminal: scrollback down"

exec-smoke: exec-smoke-arm64

exec-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/funos-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/exec-smoke.json \
	        --timeout 15 \
	        --expect "funos: boot OK" --expect "funos: init starting" \
	        --expect "funos-init: services started" --expect "funos-console: ready" \
	        --expect "funos-shell: ready" --expect "funos-child: hello" \
	        --expect "funos-init: shell exit=7" --expect "funos: task exit code=7" \
	        --expect "funos: task exit code=0"

task-timer-smoke: $(TASK_TIMER_SMOKE_RUN_TARGETS)

$(TASK_TIMER_SMOKE_BUILD_TARGETS): task-timer-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-timer-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-timer; \
	    cp target/build/$*-task-timer/$*-funos/release/funos-kernel out/$*/funos-kernel-task-timer-smoke

$(TASK_TIMER_SMOKE_RUN_TARGETS): task-timer-smoke-%: task-timer-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-timer-smoke \
	        --smoke --expect "funos: task timer starting" \
	        --expect "funos-user: timer loop" --expect "funos: timer worker" \
	        --expect "funos: task exit code=42" --expect "funos: task idle" \
	        --require-regex '(?s)funos: timer worker.*funos: task exit code=42.*funos: task idle ticks=[1-9][0-9]*'

task-multi-smoke: $(TASK_MULTI_SMOKE_RUN_TARGETS)

$(TASK_MULTI_SMOKE_BUILD_TARGETS): task-multi-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-multi-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-multi; \
	    cp target/build/$*-task-multi/$*-funos/release/funos-kernel out/$*/funos-kernel-task-multi-smoke

$(TASK_MULTI_SMOKE_RUN_TARGETS): task-multi-smoke-%: task-multi-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-multi-smoke \
	        --smoke --expect "funos: task multi starting" \
	        --expect "funos-user: about to guard fault" \
	        --expect "funos: user guard-page fault" \
	        --expect "funos: task fault terminated" \
	        --expect "funos-user: hello" --expect "funos: task exit code=42" \
	        --expect "funos: task idle" \
	        --require-regex 'funos: task idle ticks=[0-9]+'

task-badptr-smoke: $(TASK_BADPTR_SMOKE_RUN_TARGETS)

$(TASK_BADPTR_SMOKE_BUILD_TARGETS): task-badptr-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-funos -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_FUNOS_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-badptr-smoke \
	        --target targets/$*-funos.json -p funos-kernel \
	        --target-dir target/build/$*-task-badptr; \
	    cp target/build/$*-task-badptr/$*-funos/release/funos-kernel out/$*/funos-kernel-task-badptr-smoke

$(TASK_BADPTR_SMOKE_RUN_TARGETS): task-badptr-smoke-%: task-badptr-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-badptr-smoke \
	        --smoke --expect "funos: task starting" \
	        --expect "funos-user: about to bad pointer" \
	        --expect "funos: task exit code=7" \
	        --expect "funos: task idle" \
	        --require-regex 'funos: task idle ticks=[0-9]+'

$(TASK_FAULT_SMOKE_RUN_TARGETS): task-fault-smoke-%: task-fault-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel-task-fault-smoke \
	        --smoke --expect "funos: task starting" \
	        --expect "funos-user: about to fault" \
	        --expect "funos: user write-protection fault" \
	        --expect "funos: task fault terminated" \
	        --expect "funos: task idle" \
	        --require-regex 'funos: task idle ticks=[0-9]+'

run: run-x86_64

$(RUN_TARGETS): run-%: build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/funos-kernel --interactive

test-host:
	@CARGO_NET_OFFLINE=true cargo test --quiet --target-dir target/host -p funos-abi -p funos-kernel-core

# A missing marker must make the QEMU harness fail; this exercises the timeout
# and failure path without touching the kernel images.
runner-self-test: build-x86_64
	@if $(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/funos-kernel \
	        --smoke --timeout 1 --expect "funos: deliberately-missing-marker" \
	        >/dev/null 2>&1; then \
	    echo "funos: runner self-test failed (missing marker was accepted)" >&2; \
	    exit 1; \
	fi
	@echo "funos: runner self-test ok (missing marker rejected on timeout)"

clippy:
	@CARGO_NET_OFFLINE=true cargo clippy --quiet --target-dir target/host \
	    -p funos-abi -p funos-kernel-core --all-targets -- -D warnings

fmt:
	@cargo fmt --all

fmt-check:
	@cargo fmt --all -- --check

size-check: build
	@sh tools/check-size.sh

metrics: build
	@rm -rf target/metrics && mkdir -p target/metrics
	@for target in $(TARGETS); do \
	    for run in 1 2 3 4 5; do \
	        $(PYTHON) tools/qemu.py --target $$target --kernel out/$$target/funos-kernel \
	            --smoke --metrics-file target/metrics/$$target-$$run.json > /dev/null || exit 1; \
	    done; \
	done
	@$(PYTHON) tools/metrics.py target/metrics/*.json

# Local plus CI gate. CI runs this on Linux with QEMU and rustc 1.62.0.
ci: check-toolchain fmt-check clippy test-host build smoke smoke-panic smp-smoke smp-sched-smoke smp-tlb-smoke smp-ipc-smoke smp-user-smoke smp-exec-smoke smp-irq-tlb-smoke smp-tlb-multi-smoke ap-smoke ap-init-smoke user-smoke user-fault-smoke sched-smoke task-smoke task-fault-smoke task-guard-smoke task-badptr-smoke task-multi-smoke task-timer-smoke task-tlb-smoke task-stress-smoke task-ipc-smoke init-smoke shell-smoke exec-smoke posix-hello-smoke posix-file-smoke posix-stdin-smoke posix-dir-smoke posix-shell-smoke init-smoke-x86_64 shell-smoke-x86_64 exec-smoke-x86_64 h3-smoke m4b-block-smoke m4b-fs-smoke m4c-net-smoke m4c-audio-smoke desktop-smoke desktop-mouse-smoke desktop-posix-smoke h618-check h618-serial-check m4a-probe-smoke m4a-display-smoke m4a-input-smoke m4a-terminal-smoke m4a-probe-smoke-x86_64 m4a-display-smoke-x86_64 m4a-input-smoke-x86_64 m4a-terminal-smoke-x86_64 m4a-terminal-scrollback-smoke m4a-terminal-scrollback-smoke-x86_64 runner-self-test size-check

clean:
	rm -rf target out
