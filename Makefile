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
POSIX_LAUNCHER_ARM64 := out/arm64/poshell.elf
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
H618_KERNEL_ELF := $(H618_DIR)/capax.elf
H618_KERNEL_BIN := $(H618_DIR)/capax.bin
H618_SERIAL_DTB_DIR := $(H618_DIR)/serial-dtb
H618_SERIAL_KERNEL_ELF := $(H618_DIR)/capax-init.elf
H618_SERIAL_KERNEL_BIN := $(H618_DIR)/capax-init.bin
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
INITRD_NATIVE_IMAGE_ARM64 := out/arm64/initrd-native.img
H618_INITRD := $(H618_DIR)/initrd-base.img
INITRD_DESKTOP_IMAGE_ARM64 := out/arm64/initrd-desktop.img
DESKTOP_DISK_ARM64 := out/arm64/desktop.img
POSIX_HELLO_ELF := out/arm64/hello.elf
POSIX_CFILE_ELF := out/arm64/cfiletest.elf
POSIX_STDIN_ELF := out/arm64/stdintest.elf
POSIX_DIR_ELF := out/arm64/dirtest.elf
POSIX_SHELL_ELF := out/arm64/sh.elf
POSIX_UTIL_ELF := out/arm64/u.elf
POSIX_UTIL_FULL_ELF := out/arm64/u-full.elf
POSIX_SERVICE_IMAGE_ARM64 := out/arm64/posix.elf
POSIX_NET_ELF := out/arm64/nettest.elf
POSIX_TIMER_ELF := out/arm64/timertest.elf
POSIX_PERF_ELF := out/arm64/perftest.elf
POSIX_PERF_QUICK_ELF := out/arm64/perfquick.elf
POSIX_PORTCHECK_ELF := out/arm64/portcheck.elf
POSIX_FSHELLO_ELF := out/arm64/fshello.elf
POSIX_ABOUT_ELF := out/arm64/about.elf
POSIX_CALC_ELF := out/arm64/calc.elf
POSIX_NOTES_ELF := out/arm64/notes.elf
ROOTFS_IMAGE_ARM64 := out/arm64/rootfs.img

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
FAT32 := $(PYTHON) tools/fat32.py
FAT32_SIZE_MB := 64
EXT4_MKFS ?= mke2fs
EXT4_SIZE_MB := 64
EXT4_MKFS_FLAGS ?= -q -t ext4 -b 4096 -O ^has_journal,^metadata_csum -F -L CAPAX
FS_VENDOR_SOURCES := $(shell find vendor/fatfs vendor/core_io vendor/byteorder vendor/bitflags vendor/log vendor/cfg-if vendor/rustc_version vendor/semver vendor/ext4_rs vendor/bitflags2 -type f 2>/dev/null)
NET_VENDOR_SOURCES := $(shell find vendor/smoltcp vendor/heapless vendor/managed vendor/hash32 vendor/stable_deref_trait -type f 2>/dev/null)
RUSTC ?= rustc
RUSTC_SYSROOT := $(shell $(RUSTC) --print sysroot)
HOST_TRIPLE := $(shell $(RUSTC) -vV | sed -n 's/^host: //p')
RUST_LD := $(RUSTC_SYSROOT)/lib/rustlib/$(HOST_TRIPLE)/bin/rust-lld
CB_SOURCES := $(shell find vendor/compiler_builtins/src -type f 2>/dev/null)
uc = $(shell printf '%s' '$1' | tr '[:lower:]' '[:upper:]')

.PHONY: unix-demo userland-demo userland-demo-reset fs-exec-demo apps-demo desktop-apps-smoke desktop-apps-smoke-arm64 posix-apps-smoke posix-apps-smoke-arm64 posix-net-smoke posix-net-smoke-arm64 posix-tcp-server-smoke posix-tcp-server-smoke-arm64 posix-timer-smoke posix-timer-smoke-arm64 native-smoke native-smoke-arm64 initrd-native-image-arm64 perf-harness-smoke perf-harness-smoke-arm64 perf-baseline perf-baseline-arm64 perf-hvf-check perf-hvf-check-arm64
.PHONY: m4b-fs-ext4-smoke m4b-fs-ext4-smoke-arm64 posix-file-ext4-smoke posix-file-ext4-smoke-arm64 posix-dir-ext4-smoke posix-dir-ext4-smoke-arm64 posix-fs-exec-smoke posix-fs-exec-smoke-arm64 rootfs-image-arm64 posix-apps-smoke posix-apps-smoke-arm64 desktop-apps-smoke desktop-apps-smoke-arm64 apps-demo
.PHONY: all build check-toolchain test-host runner-self-test clippy fmt fmt-check \
        smoke smoke-panic user-smoke user-fault-smoke sched-smoke task-smoke task-fault-smoke \
        task-guard-smoke task-badptr-smoke task-multi-smoke task-timer-smoke task-tlb-smoke task-stress-smoke task-ipc-smoke smp-smoke $(SMP_SMOKE_RUN_TARGETS) smp-sched-smoke $(SMP_SCHED_SMOKE_BUILD_TARGETS) $(SMP_SCHED_SMOKE_RUN_TARGETS) smp-tlb-smoke $(SMP_TLB_SMOKE_RUN_TARGETS) smp-ipc-smoke $(SMP_IPC_SMOKE_BUILD_TARGETS) $(SMP_IPC_SMOKE_RUN_TARGETS) smp-user-smoke $(SMP_USER_SMOKE_BUILD_TARGETS) $(SMP_USER_SMOKE_RUN_TARGETS) smp-exec-smoke $(SMP_EXEC_SMOKE_BUILD_TARGETS) $(SMP_EXEC_SMOKE_RUN_TARGETS) smp-irq-tlb-smoke $(SMP_IRQ_TLB_SMOKE_BUILD_TARGETS) $(SMP_IRQ_TLB_SMOKE_RUN_TARGETS) smp-tlb-multi-smoke $(SMP_TLB_MULTI_SMOKE_BUILD_TARGETS) $(SMP_TLB_MULTI_SMOKE_RUN_TARGETS) ap-smoke ap-smoke-x86_64 ap-smoke-x86_32 ap-smoke-arm32 ap-init-smoke ap-smoke-arm64 ap-init-smoke-arm64 m4b-block-smoke m4b-block-smoke-arm64 m4b-fs-smoke m4b-fs-smoke-arm64 m4b-fs-demo posix-hello-build posix-hello-smoke posix-hello-smoke-arm64 posix-file-build posix-file-smoke posix-file-smoke-arm64 posix-stdin-smoke posix-stdin-smoke-arm64 posix-dir-smoke posix-dir-smoke-arm64 posix-shell-smoke posix-shell-smoke-arm64 posix-fs-exec-smoke posix-fs-exec-smoke-arm64 rootfs-image-arm64 m4c-net-smoke m4c-net-smoke-arm64 m4c-audio-smoke m4c-audio-smoke-arm64 m4c-audio-demo desktop-smoke desktop-smoke-arm64 desktop-mouse-smoke desktop-mouse-smoke-arm64 desktop-posix-smoke desktop-posix-smoke-arm64 desktop-demo initrd-desktop initrd-desktop-image-arm64 h618-build h618-check h618-firmware h618-sd h618-serial-build h618-serial-check h618-serial-sd init-smoke shell-smoke exec-smoke init-image-arm64 initrd-image-arm64 init-image-x86_64 initrd-image-x86_64 init-smoke-build-x86_64 init-smoke-x86_64 m4a-probe-smoke m4a-probe-smoke-arm64 m4a-probe-smoke-x86_64 m4a-display-smoke m4a-display-smoke-arm64 m4a-display-smoke-x86_64 m4a-input-smoke m4a-input-smoke-arm64 m4a-input-smoke-x86_64 h3-smoke h3-smoke-build m4a-terminal-smoke m4a-terminal-smoke-arm64 m4a-terminal-smoke-x86_64 m4a-terminal-scrollback-smoke m4a-terminal-scrollback-smoke-arm64 m4a-terminal-scrollback-smoke-x86_64 exec-smoke-x86_64 shell-smoke-x86_64 run ci size-check metrics clean \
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
        $(TASK_IPC_SMOKE_RUN_TARGETS) init-smoke shell-smoke exec-smoke init-smoke-kernel-arm64 init-smoke-build-arm64 \
        init-smoke-arm64 shell-smoke-arm64 exec-smoke-arm64

all: build

build: check-toolchain $(BUILD_TARGETS)

check-toolchain:
	@sh tools/check-toolchain.sh

# Build the offline rust-src + compiler_builtins sysroot once per target.
target/sysroot/%-capax/.stamp: tools/build-sysroot.sh tools/check-toolchain.sh \
                               targets/%-capax.json $(CB_SOURCES)
	@sh tools/build-sysroot.sh $*-capax targets/$*-capax.json
	@touch $@

$(BUILD_TARGETS): build-%: target/sysroot/%-capax/.stamp targets/%.ld
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target targets/$*-capax.json \
	        -p capax-kernel --target-dir target/build/$*; \
	    cp target/build/$*/$*-capax/release/capax-kernel out/$*/capax-kernel

# Test-only images that panic after the boot summary, used to exercise the
# shared panic handler path.
$(PANIC_TARGETS): panic-%: target/sysroot/%-capax/.stamp targets/%.ld
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features panic-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-panic; \
	    cp target/build/$*-panic/$*-capax/release/capax-kernel out/$*/capax-kernel-panic

smoke: $(SMOKE_TARGETS)

$(SMOKE_TARGETS): smoke-%: build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel --smoke

smoke-panic: $(SMOKE_PANIC_TARGETS)

$(SMOKE_PANIC_TARGETS): smoke-panic-%: panic-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-panic --smoke-panic

user-smoke: $(USER_SMOKE_RUN_TARGETS)

$(USER_SMOKE_BUILD_TARGETS): user-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features user-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-user; \
	    cp target/build/$*-user/$*-capax/release/capax-kernel out/$*/capax-kernel-user-smoke

$(USER_SMOKE_RUN_TARGETS): user-smoke-%: user-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-user-smoke \
	        --smoke --expect "capax: user guards=ok" \
	        --expect "capax-user: hello" --expect "capax: user exit code=42"

user-fault-smoke: $(USER_FAULT_SMOKE_RUN_TARGETS)

$(USER_FAULT_SMOKE_BUILD_TARGETS): user-fault-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features user-fault-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-user-fault; \
	    cp target/build/$*-user-fault/$*-capax/release/capax-kernel out/$*/capax-kernel-user-fault-smoke

$(USER_FAULT_SMOKE_RUN_TARGETS): user-fault-smoke-%: user-fault-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-user-fault-smoke \
	        --smoke --expect "capax: user guards=ok" \
	        --expect "capax-user: about to fault" \
	        --expect "capax: user exception" \
	        --expect "capax: user write-protection fault" \
	        --expect "capax: user fault handled"

sched-smoke: $(SCHED_SMOKE_RUN_TARGETS)

$(SCHED_SMOKE_BUILD_TARGETS): sched-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features sched-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-sched; \
	    cp target/build/$*-sched/$*-capax/release/capax-kernel out/$*/capax-kernel-sched-smoke

$(SCHED_SMOKE_RUN_TARGETS): sched-smoke-%: sched-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-sched-smoke \
	        --smoke --expect "capax: sched starting" \
	        --expect "capax: sched worker=2" --expect "capax: sched preempt ok" \
	        --expect "capax: sched idle" \
	        --require-regex 'capax: sched idle ticks=[1-9][0-9]*'

task-smoke: $(TASK_SMOKE_RUN_TARGETS)

$(TASK_SMOKE_BUILD_TARGETS): task-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task; \
	    cp target/build/$*-task/$*-capax/release/capax-kernel out/$*/capax-kernel-task-smoke

$(TASK_SMOKE_RUN_TARGETS): task-smoke-%: task-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-smoke \
	        --smoke --expect "capax: capability self-test ok" \
	        --expect "capax: ipc self-test ok" --expect "capax: vm self-test ok" \
	        --expect "capax: process self-test ok" \
	        --expect "capax: shared-memory self-test ok" --expect "capax: task starting" \
	        --expect "capax-user: hello" --expect "capax: task exit code=42" \
	        --expect "capax: task idle" \
	        --require-regex 'capax: task idle ticks=[0-9]+'

task-fault-smoke: $(TASK_FAULT_SMOKE_RUN_TARGETS)

$(TASK_FAULT_SMOKE_BUILD_TARGETS): task-fault-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-fault-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-fault; \
	    cp target/build/$*-task-fault/$*-capax/release/capax-kernel out/$*/capax-kernel-task-fault-smoke

task-guard-smoke: $(TASK_GUARD_SMOKE_RUN_TARGETS)

$(TASK_GUARD_SMOKE_BUILD_TARGETS): task-guard-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-guard-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-guard; \
	    cp target/build/$*-task-guard/$*-capax/release/capax-kernel out/$*/capax-kernel-task-guard-smoke

$(TASK_GUARD_SMOKE_RUN_TARGETS): task-guard-smoke-%: task-guard-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-guard-smoke \
	        --smoke --expect "capax: task starting" \
	        --expect "capax-user: about to guard fault" \
	        --expect "capax: user guard-page fault" \
	        --expect "capax: task fault terminated" \
	        --expect "capax: task idle" \
	        --require-regex 'capax: task idle ticks=[0-9]+'

task-stress-smoke: $(TASK_STRESS_SMOKE_RUN_TARGETS)

$(TASK_STRESS_SMOKE_BUILD_TARGETS): task-stress-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-stress-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-stress; \
	    cp target/build/$*-task-stress/$*-capax/release/capax-kernel out/$*/capax-kernel-task-stress-smoke

$(TASK_STRESS_SMOKE_RUN_TARGETS): task-stress-smoke-%: task-stress-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-stress-smoke \
	        --smoke --expect "capax: stress starting" \
	        --expect "capax-user: about to guard fault" --expect "capax-user: hello" \
	        --expect "capax: task idle" \
	        --require-regex '(?s)(?:.*?capax-user: about to guard fault){4}' \
	        --require-regex '(?s)(?:.*?capax: task fault terminated){4}' \
	        --require-regex '(?s)(?:.*?capax-user: hello){4}' \
	        --require-regex '(?s)(?:.*?capax: task exit code=42){4}' \
	        --require-regex 'capax: task idle ticks=[0-9]+'

task-tlb-smoke: $(TASK_TLB_SMOKE_RUN_TARGETS)

$(TASK_TLB_SMOKE_BUILD_TARGETS): task-tlb-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-tlb-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-tlb; \
	    cp target/build/$*-task-tlb/$*-capax/release/capax-kernel out/$*/capax-kernel-task-tlb-smoke

$(TASK_TLB_SMOKE_RUN_TARGETS): task-tlb-smoke-%: task-tlb-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-tlb-smoke \
	        --smoke --expect "capax: task tlb starting" \
	        --expect "capax-user: timer loop" --expect "capax: tlb shootdown" \
	        --expect "capax: tlb fault observed" \
	        --expect "capax: task fault terminated" --expect "capax: task idle" \
	        --require-regex '(?s)capax: tlb shootdown.*capax: tlb fault observed.*capax: task fault terminated.*capax: task idle ticks=[0-9]+'

task-ipc-smoke: $(TASK_IPC_SMOKE_RUN_TARGETS)

$(TASK_IPC_SMOKE_BUILD_TARGETS): task-ipc-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-ipc-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-ipc; \
	    cp target/build/$*-task-ipc/$*-capax/release/capax-kernel out/$*/capax-kernel-task-ipc-smoke

$(TASK_IPC_SMOKE_RUN_TARGETS): task-ipc-smoke-%: task-ipc-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-ipc-smoke \
	        --smoke --expect "capax: capability self-test ok" \
	        --expect "capax: ipc self-test ok" --expect "capax: vm self-test ok" \
	        --expect "capax: process self-test ok" \
	        --expect "capax: shared-memory self-test ok" --expect "capax: task starting" \
	        --expect "capax-user: ipc ok" --expect "capax: task exit code=42" \
	        --expect "capax: task idle" \
	        --require-regex 'capax: task idle ticks=[0-9]+'

smp-smoke: $(SMP_SMOKE_RUN_TARGETS)

smp-sched-smoke: $(SMP_SCHED_SMOKE_RUN_TARGETS)

smp-user-smoke: $(SMP_USER_SMOKE_RUN_TARGETS)

$(SMP_USER_SMOKE_BUILD_TARGETS): smp-user-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-user-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-smp-user; \
	    cp target/build/$*-smp-user/$*-capax/release/capax-kernel out/$*/capax-kernel-smp-user-smoke

$(SMP_USER_SMOKE_RUN_TARGETS): smp-user-smoke-%: smp-user-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-user-smoke \
	        --smoke --smp 2 --timeout 15 --expect "capax: smp user starting" \
	        --require-regex '(?s)(?:.*capax-user: hello){2}' \
	        --require-regex '(?s)(?:.*capax: task exit code=42){2}'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-user-smoke \
	        --smoke --smp 4 --timeout 15 --expect "capax: smp user starting" \
	        --require-regex '(?s)(?:.*capax-user: hello){4}' \
	        --require-regex '(?s)(?:.*capax: task exit code=42){4}'

smp-irq-tlb-smoke: $(SMP_IRQ_TLB_SMOKE_RUN_TARGETS)

$(SMP_IRQ_TLB_SMOKE_BUILD_TARGETS): smp-irq-tlb-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-irq-tlb-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-smp-irq-tlb; \
	    cp target/build/$*-smp-irq-tlb/$*-capax/release/capax-kernel out/$*/capax-kernel-smp-irq-tlb-smoke

$(SMP_IRQ_TLB_SMOKE_RUN_TARGETS): smp-irq-tlb-smoke-%: smp-irq-tlb-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-irq-tlb-smoke \
	        --smoke --smp 2 --timeout 20 --expect "capax: smp irq tlb stress starting" \
	        --require-regex 'capax: smp irq tlb stress ok rounds=64 cpus=2 ipi=[1-9][0-9]*'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-irq-tlb-smoke \
	        --smoke --smp 4 --timeout 20 --expect "capax: smp irq tlb stress starting" \
	        --require-regex 'capax: smp irq tlb stress ok rounds=64 cpus=4 ipi=[1-9][0-9]*'

smp-tlb-multi-smoke: $(SMP_TLB_MULTI_SMOKE_RUN_TARGETS)

$(SMP_TLB_MULTI_SMOKE_BUILD_TARGETS): smp-tlb-multi-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-tlb-multi-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-smp-tlb-multi; \
	    cp target/build/$*-smp-tlb-multi/$*-capax/release/capax-kernel out/$*/capax-kernel-smp-tlb-multi-smoke

$(SMP_TLB_MULTI_SMOKE_RUN_TARGETS): smp-tlb-multi-smoke-%: smp-tlb-multi-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-tlb-multi-smoke \
	        --smoke --smp 2 --timeout 20 --expect "capax: smp tlb multi stress starting" \
	        --require-regex 'capax: smp tlb multi stress ok rounds=64 cpus=2 initiators=2 shoots=128 ipi=[1-9][0-9]*'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-tlb-multi-smoke \
	        --smoke --smp 4 --timeout 20 --expect "capax: smp tlb multi stress starting" \
	        --require-regex 'capax: smp tlb multi stress ok rounds=64 cpus=4 initiators=4 shoots=256 ipi=[1-9][0-9]*'

smp-exec-smoke: $(SMP_EXEC_SMOKE_RUN_TARGETS)

$(SMP_EXEC_SMOKE_BUILD_TARGETS): smp-exec-smoke-build-%: build-% $(INITRD_IMAGE_ARM64)
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-exec-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-smp-exec; \
	    cp target/build/$*-smp-exec/$*-capax/release/capax-kernel out/$*/capax-kernel-smp-exec-smoke

$(SMP_EXEC_SMOKE_RUN_TARGETS): smp-exec-smoke-%: smp-exec-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-exec-smoke \
	        --smoke --initrd out/arm64/initrd.img --smp 2 --timeout 20 \
	        --expect "capax: smp exec starting" \
	        --require-regex '(?s)(?:.*capax-execstress: start){4}' \
	        --require-regex '(?s)(?:.*capax-child: hello){4}' \
	        --require-regex '(?s)(?:.*capax: task exit code=7){4}'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-exec-smoke \
	        --smoke --initrd out/arm64/initrd.img --smp 4 --timeout 20 \
	        --expect "capax: smp exec starting" \
	        --require-regex '(?s)(?:.*capax-execstress: start){8}' \
	        --require-regex '(?s)(?:.*capax-child: hello){8}' \
	        --require-regex '(?s)(?:.*capax: task exit code=7){8}'

smp-ipc-smoke: $(SMP_IPC_SMOKE_RUN_TARGETS)

$(SMP_IPC_SMOKE_BUILD_TARGETS): smp-ipc-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-ipc-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-smp-ipc; \
	    cp target/build/$*-smp-ipc/$*-capax/release/capax-kernel out/$*/capax-kernel-smp-ipc-smoke

$(SMP_IPC_SMOKE_RUN_TARGETS): smp-ipc-smoke-%: smp-ipc-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-ipc-smoke \
	        --smoke --smp 2 --timeout 15 --expect "capax: smp ipc starting" \
	        --expect "capax: smp ipc signal cpu=1" \
	        --expect "capax-user: smp ipc ok" --expect "capax: task exit code=42" \
	        --require-regex '(?s)capax: smp ipc signal cpu=1.*capax-user: smp ipc ok.*capax: task exit code=42'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-ipc-smoke \
	        --smoke --smp 4 --timeout 15 --expect "capax: smp ipc starting" \
	        --expect "capax: smp ipc signal cpu=1" \
	        --expect "capax-user: smp ipc ok" --expect "capax: task exit code=42" \
	        --require-regex '(?s)capax: smp ipc signal cpu=1.*capax-user: smp ipc ok.*capax: task exit code=42'

smp-tlb-smoke: $(SMP_TLB_SMOKE_RUN_TARGETS)

$(SMP_TLB_SMOKE_RUN_TARGETS): smp-tlb-smoke-%: task-tlb-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-tlb-smoke \
	        --smoke --smp 2 --timeout 20 --expect "capax: task tlb starting" \
	        --expect "capax-user: timer loop" --expect "capax: tlb shootdown" \
	        --expect "capax: tlb fault observed" --expect "capax: task fault terminated" \
	        --expect "capax: task idle" \
	        --require-regex '(?s)capax: tlb shootdown.*capax: tlb fault observed.*capax: task fault terminated.*capax: task idle ticks=[0-9]+'
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-tlb-smoke \
	        --smoke --smp 4 --timeout 20 --expect "capax: task tlb starting" \
	        --expect "capax-user: timer loop" --expect "capax: tlb shootdown" \
	        --expect "capax: tlb fault observed" --expect "capax: task fault terminated" \
	        --expect "capax: task idle" \
	        --require-regex '(?s)capax: tlb shootdown.*capax: tlb fault observed.*capax: task fault terminated.*capax: task idle ticks=[0-9]+'

$(SMP_SCHED_SMOKE_BUILD_TARGETS): smp-sched-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features smp-sched-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-smp-sched; \
	    cp target/build/$*-smp-sched/$*-capax/release/capax-kernel out/$*/capax-kernel-smp-sched-smoke

$(SMP_SCHED_SMOKE_RUN_TARGETS): smp-sched-smoke-%: smp-sched-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-sched-smoke \
	        --smoke --smp 2 --timeout 15 \
	        --expect "capax: smp sched starting" --expect "capax: cpu 1 sched worker" \
	        --expect "capax: smp sched ok" --expect "capax: smp ipi=1" \
	        --expect "capax: cpu 1 timer ok" --expect "capax: smp online=2" \
	        --expect "capax: smp tlb ok"
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-smp-sched-smoke \
	        --smoke --smp 4 --timeout 15 \
	        --expect "capax: cpu 3 sched worker" --expect "capax: smp sched ok" \
	        --expect "capax: smp ipi=3" --expect "capax: cpu 3 timer ok" \
	        --expect "capax: smp online=4" --expect "capax: smp tlb ok"


ap-smoke: ap-smoke-arm64 ap-smoke-x86_64 ap-smoke-x86_32 ap-smoke-arm32

ap-smoke-x86_32: build-x86_32
	@$(PYTHON) tools/qemu.py --target x86_32 --kernel out/x86_32/capax-kernel \
	        --smoke --smp 2 --timeout 15 --expect "capax: cpu 1 online" \
	        --expect "capax: smp online=2"
	@$(PYTHON) tools/qemu.py --target x86_32 --kernel out/x86_32/capax-kernel \
	        --smoke --smp 4 --timeout 15 --expect "capax: cpu 3 online" \
	        --expect "capax: smp online=4"

ap-smoke-arm32: build-arm32
	@$(PYTHON) tools/qemu.py --target arm32 --kernel out/arm32/capax-kernel \
	        --smoke --smp 2 --timeout 15 --expect "capax: cpu 1 online" \
	        --expect "capax: smp online=2"
	@$(PYTHON) tools/qemu.py --target arm32 --kernel out/arm32/capax-kernel \
	        --smoke --smp 4 --timeout 15 --expect "capax: cpu 3 online" \
	        --expect "capax: smp online=4"

ap-smoke-x86_64: build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel \
	        --smoke --smp 2 --timeout 15 --expect "capax: cpu 1 online" \
	        --expect "capax: smp online=2"
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel \
	        --smoke --smp 4 --timeout 15 --expect "capax: cpu 3 online" \
	        --expect "capax: smp online=4"

ap-smoke-arm64: build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel \
	        --smoke --smp 2 --expect "capax: cpu 1 online" \
	        --expect "capax: cpu 1 timer ok" --expect "capax: smp online=2" \
	        --expect "capax: smp ap_timers=1"
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel \
	        --smoke --smp 4 --expect "capax: cpu 3 online" \
	        --expect "capax: cpu 3 timer ok" --expect "capax: smp online=4" \
	        --expect "capax: smp ap_timers=3"

ap-init-smoke: ap-init-smoke-arm64

ap-init-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --smp 2 --timeout 15 \
	        --expect "capax: cpu 1 online" --expect "capax: cpu 1 timer ok" \
	        --expect "capax: smp online=2" --expect "capax: smp ap_timers=1" \
	        --expect "capax-init: shared memory ok" \
	        --expect "capax-init: capability transfer ok" \
	        --expect "capax-init: device manager started" \
	        --expect "capax-dmanager: ready" \
	        --expect "capax-init: device probe done" \
	        --expect "capax-init: device irq path ok" \
	        --expect "capax-init: dma buffer mapping ok" \
	        --expect "capax-init: surface mapping ok" --expect "capax> "


$(SMP_SMOKE_RUN_TARGETS): smp-smoke-%: build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel \
	        --smoke --smp 2 --expect "capax: cpus=2" --expect "capax: cpu[1] id=0x1"
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel \
	        --smoke --smp 4 --expect "capax: cpus=4" --expect "capax: cpu[3] id=0x3"

init-image-arm64: $(INIT_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64)

init-image-x86_64: $(INIT_IMAGE_X86_64) $(CHILD_IMAGE_X86_64) $(CONSOLE_IMAGE_X86_64) $(SHELL_IMAGE_X86_64) $(SHARED_IMAGE_X86_64) $(NOTIFIER_IMAGE_X86_64) $(DEVICE_MANAGER_IMAGE_X86_64) $(EXECSTRESS_IMAGE_X86_64) $(DISPLAY_IMAGE_X86_64) $(INPUT_IMAGE_X86_64) $(TERMINAL_IMAGE_X86_64)

initrd-image-x86_64: $(INITRD_IMAGE_X86_64)

# x86_64 user images use a dedicated small-code-model target and linker script.
# Only the serial init/shell dependency set is built until the x86_64 visual
# services are ported.
define build_x86_64_user
out/x86_64/$(1).elf: target/sysroot/x86_64-user-capax/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/$(2)/Cargo.toml user/$(2)/src/main.rs
	@mkdir -p out/x86_64 target/build/user-$(2)-x86_64
	@set -eu; \
	    cd $(ROOT)/user/$(2) && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_CAPAX_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-capax.json \
	        --target-dir $(ROOT)/target/build/user-$(2)-x86_64; \
	    cp $(ROOT)/target/build/user-$(2)-x86_64/x86_64-user-capax/release/$(3) $(ROOT)/out/x86_64/$(1).elf
endef
$(eval $(call build_x86_64_user,init,init,capax-init))
$(eval $(call build_x86_64_user,child,child,capax-child))
$(eval $(call build_x86_64_user,console,console-service,capax-console-service))
$(eval $(call build_x86_64_user,shell,shell,capax-shell))
$(eval $(call build_x86_64_user,shared,shared,capax-shared))
$(eval $(call build_x86_64_user,notifier,notifier,capax-notifier))
$(eval $(call build_x86_64_user,device-manager,device-manager,capax-device-manager))
$(eval $(call build_x86_64_user,execstress,execstress,capax-execstress))

$(DISPLAY_IMAGE_X86_64): target/sysroot/x86_64-user-capax/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/display/Cargo.toml user/display/src/main.rs
	@mkdir -p out/x86_64 target/build/user-display-x86_64
	@set -eu; \
	    cd $(ROOT)/user/display && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_CAPAX_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-capax.json \
	        --target-dir $(ROOT)/target/build/user-display-x86_64; \
	    cp $(ROOT)/target/build/user-display-x86_64/x86_64-user-capax/release/capax-display-service $(ROOT)/out/x86_64/display.elf

$(INPUT_IMAGE_X86_64): target/sysroot/x86_64-user-capax/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/input/Cargo.toml user/input/src/main.rs
	@mkdir -p out/x86_64 target/build/user-input-x86_64
	@set -eu; \
	    cd $(ROOT)/user/input && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_CAPAX_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-capax.json \
	        --target-dir $(ROOT)/target/build/user-input-x86_64; \
	    cp $(ROOT)/target/build/user-input-x86_64/x86_64-user-capax/release/capax-input-service $(ROOT)/out/x86_64/input.elf

$(TERMINAL_IMAGE_X86_64): target/sysroot/x86_64-user-capax/.stamp targets/x86_64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/terminal/Cargo.toml user/terminal/src/main.rs user/terminal/src/font8x16.rs
	@mkdir -p out/x86_64 target/build/user-terminal-x86_64
	@set -eu; \
	    cd $(ROOT)/user/terminal && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_USER_CAPAX_RUSTFLAGS="--sysroot $(ROOT)/target/sysroot/x86_64-user-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64-user.ld" \
	    cargo build --release --quiet --target $(ROOT)/targets/x86_64-user-capax.json \
	        --target-dir $(ROOT)/target/build/user-terminal-x86_64; \
	    cp $(ROOT)/target/build/user-terminal-x86_64/x86_64-user-capax/release/capax-terminal-service $(ROOT)/out/x86_64/terminal.elf

$(INITRD_IMAGE_X86_64): $(INIT_IMAGE_X86_64) $(CHILD_IMAGE_X86_64) $(CONSOLE_IMAGE_X86_64) $(SHELL_IMAGE_X86_64) $(SHARED_IMAGE_X86_64) $(NOTIFIER_IMAGE_X86_64) $(DEVICE_MANAGER_IMAGE_X86_64) $(EXECSTRESS_IMAGE_X86_64) $(DISPLAY_IMAGE_X86_64) $(INPUT_IMAGE_X86_64) $(TERMINAL_IMAGE_X86_64) tools/make_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/x86_64/initrd.img \
	        init=$(ROOT)/out/x86_64/init.elf child=$(ROOT)/out/x86_64/child.elf \
	        console=$(ROOT)/out/x86_64/console.elf shell=$(ROOT)/out/x86_64/shell.elf \
	        shared=$(ROOT)/out/x86_64/shared.elf notifier=$(ROOT)/out/x86_64/notifier.elf \
	        device-manager=$(ROOT)/out/x86_64/device-manager.elf \
	        execstress=$(ROOT)/out/x86_64/execstress.elf \
	        display=$(ROOT)/out/x86_64/display.elf input=$(ROOT)/out/x86_64/input.elf \
	        terminal=$(ROOT)/out/x86_64/terminal.elf

h3-smoke-build: target/sysroot/arm32-capax/.stamp targets/arm32.ld
	@mkdir -p out/arm32 target/build/arm32-h3
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm32-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm32.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM32_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features board-h3 --target targets/arm32-capax.json \
	        -p capax-kernel --target-dir target/build/arm32-h3; \
	    cp target/build/arm32-h3/arm32-capax/release/capax-kernel out/arm32/capax-kernel-h3

h3-smoke: h3-smoke-build
	@$(PYTHON) tools/qemu.py --target arm32-h3 --kernel out/arm32/capax-kernel-h3 \
	        --smoke --timeout 10 --expect "capax: arch=arm32 protocol=unknown" \
	        --expect "capax: memory_regions=2 usable_bytes=1071644672 modules=0" \
	        --expect "capax: cpus=1 start=unknown" \
	        --expect "capax: boot OK" --expect "capax: mmu=wx" \
	        --expect "capax: smp online=1 boot=0"

init-smoke-build-x86_64: build-x86_64 $(INITRD_IMAGE_X86_64)
	@mkdir -p out/x86_64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/x86_64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/x86_64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_X86_64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features init-smoke \
	        --target targets/x86_64-capax.json -p capax-kernel \
	        --target-dir target/build/x86_64-init; \
	    cp target/build/x86_64-init/x86_64-capax/release/capax-kernel out/x86_64/capax-kernel-init-smoke

init-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --initrd out/x86_64/initrd.img --timeout 30 \
	        --expect "capax: capability self-test ok" \
	        --expect "capax: ipc self-test ok" --expect "capax: vm self-test ok" \
	        --expect "capax: capability-transfer self-test ok" \
	        --expect "capax: device self-test ok" \
	        --expect "capax: dma self-test ok" \
	        --expect "capax: process self-test ok" \
	        --expect "capax: shared-memory self-test ok" --expect "capax: init starting" \
	        --expect "capax-init: hello" --expect "capax-init: shared memory ok" \
	        --expect "capax-init: spawned child" \
	        --expect "capax-init: notification wait ok" \
	        --expect "capax-init: capability transfer ok" \
	        --expect "capax-init: device manager started" \
	        --expect "capax-dmanager: ready" \
	        --expect "capax-init: device probe done" \
	        --expect "capax-init: dma buffer mapping ok" \
	        --expect "capax-init: surface mapping ok" \
	        --expect "capax-child: hello" --expect "capax-init: child exit=7" \
	        --expect "capax: task exit code=7" \
	        --expect "capax-init: services started" \
	        --expect "capax-console: ready" --expect "capax-shell: ready" \
	        --expect "capax> "

shell-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --initrd out/x86_64/initrd.img --script tools/shell-smoke.json \
	        --timeout 15 \
	        --expect "capax: boot OK" --expect "capax: init starting" \
	        --expect "capax-init: hello" --expect "capax-init: spawned child" \
	        --expect "capax-child: hello" --expect "capax-init: child exit=7" \
	        --expect "capax-init: services started" --expect "capax-console: ready" \
	        --expect "capax-shell: ready" \
	        --expect "commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "hello-shell" --expect "exit 7" \
	        --expect "capax-shell: bye" --expect "capax-init: shell exit=42" \
	        --expect "capax: task exit code=42" --expect "capax: task exit code=0"

m4a-probe-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 20 \
	        --expect "capax: devices=2 virtio_mmio=0" \
	        --expect "capax-init: gpu device found" \
	        --expect "capax-init: input device found" \
	        --expect "capax-init: device irq path ok" \
	        --expect "capax-init: dma buffer mapping ok" \
	        --expect "capax-init: surface mapping ok" \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-display: start" \
	        --expect "capax-display: virtio pci ok" \
	        --expect "capax-display: irq ok" \
	        --expect "capax-display: test pattern ready" \
	        --expect "capax-display: surface shared" \
	        --expect "capax-input: start" \
	        --expect "capax-input: virtio pci ok" \
	        --expect "capax-input: ready" \
	        --expect "capax-terminal: start" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-shell: ready"

m4a-display-smoke-x86_64: init-smoke-build-x86_64
	@rm -f out/x86_64/display.ppm
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --gpu-only --initrd out/x86_64/initrd.img --timeout 20 \
	        --expect "capax-init: gpu device found" \
	        --expect "capax-init: device irq path ok" \
	        --expect "capax-init: display started" \
	        --expect "capax-display: start" \
	        --expect "capax-display: virtio pci ok" \
	        --expect "capax-display: queue ok" \
	        --expect "capax-display: irq ok" \
	        --expect "capax-display: display info 640x480" \
	        --expect "capax-display: resource ok" \
	        --expect "capax-display: backing ok" \
	        --expect "capax-display: scanout ok" \
	        --expect "capax-display: transfer ok" \
	        --expect "capax-display: flush ok" \
	        --expect "capax-display: test pattern ready" \
	        --qmp-screendump out/x86_64/display.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 10,10,ff0000 \
	        --expect-pixel 630,10,00ff00 \
	        --expect-pixel 10,470,0000ff \
	        --expect-pixel 630,470,ffffff

m4a-input-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 20 \
	        --script tools/input-smoke.json \
	        --expect "capax-init: input device found" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-input: start" \
	        --expect "capax-input: virtio pci ok" \
	        --expect "capax-input: queue ok" \
	        --expect "capax-input: ready" \
	        --expect "capax-input: irq ok" \
	        --expect "capax-input: key type=1 code=30 value=1" \
	        --expect "capax-input: key type=1 code=30 value=0"

m4a-terminal-smoke-x86_64: init-smoke-build-x86_64
	@rm -f out/x86_64/terminal.ppm
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 30 \
	        --script tools/terminal-smoke.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-terminal: start" \
	        --expect "capax-terminal: surface 640x480" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-shell: ready" \
	        --expect "capax-terminal: out capax> help" \
	        --expect "capax-terminal: out commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "capax-terminal: out capax> echo hi" \
	        --expect "capax-terminal: out hi" \
	        --expect "capax-terminal: out capax> echo Hello, World!" \
	        --expect "capax-terminal: out Hello, World!" \
	        --require-regex '(?s)(?:.*capax-terminal: prompt){4}' \
	        --qmp-screendump out/x86_64/terminal.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 2,4,ffffff \
	        --expect-pixel 630,470,000000

initrd-image-arm64: $(INITRD_IMAGE_ARM64)

$(INIT_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/init/Cargo.toml user/init/src/main.rs
	@mkdir -p out/arm64 target/build/user-init-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/init && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-init-arm64; \
	    cp $(ROOT)/target/build/user-init-arm64/arm64-capax/release/capax-init $(ROOT)/out/arm64/init.elf

$(INIT_DESKTOP_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/init/Cargo.toml user/init/src/main.rs
	@mkdir -p out/arm64 target/build/user-init-desktop-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/init && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features desktop-ui --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-init-desktop-arm64; \
	    cp $(ROOT)/target/build/user-init-desktop-arm64/arm64-capax/release/capax-init $(ROOT)/out/arm64/init-desktop.elf

$(CHILD_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/child/Cargo.toml user/child/src/main.rs
	@mkdir -p out/arm64 target/build/user-child-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/child && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-child-arm64; \
	    cp $(ROOT)/target/build/user-child-arm64/arm64-capax/release/capax-child $(ROOT)/out/arm64/child.elf

$(CONSOLE_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/console-service/Cargo.toml user/console-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-console-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/console-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-console-arm64; \
	    cp $(ROOT)/target/build/user-console-arm64/arm64-capax/release/capax-console-service $(ROOT)/out/arm64/console.elf

$(SHELL_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/shell/Cargo.toml user/shell/src/main.rs
	@mkdir -p out/arm64 target/build/user-shell-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/shell && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-shell-arm64; \
	    cp $(ROOT)/target/build/user-shell-arm64/arm64-capax/release/capax-shell $(ROOT)/out/arm64/shell.elf

$(POSIX_LAUNCHER_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/shell/Cargo.toml user/shell/src/main.rs
	@mkdir -p out/arm64 target/build/user-poshell-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/shell && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features auto-posix --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-poshell-arm64; \
	    cp $(ROOT)/target/build/user-poshell-arm64/arm64-capax/release/capax-shell $(ROOT)/out/arm64/poshell.elf

$(SHARED_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/shared/Cargo.toml user/shared/src/main.rs
	@mkdir -p out/arm64 target/build/user-shared-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/shared && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-shared-arm64; \
	    cp $(ROOT)/target/build/user-shared-arm64/arm64-capax/release/capax-shared $(ROOT)/out/arm64/shared.elf

$(NOTIFIER_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/notifier/Cargo.toml user/notifier/src/main.rs
	@mkdir -p out/arm64 target/build/user-notifier-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/notifier && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-notifier-arm64; \
	    cp $(ROOT)/target/build/user-notifier-arm64/arm64-capax/release/capax-notifier $(ROOT)/out/arm64/notifier.elf

$(EXECSTRESS_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/execstress/Cargo.toml user/execstress/src/main.rs
	@mkdir -p out/arm64 target/build/user-execstress-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/execstress && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-execstress-arm64; \
	    cp $(ROOT)/target/build/user-execstress-arm64/arm64-capax/release/capax-execstress $(ROOT)/out/arm64/execstress.elf

$(DISPLAY_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/display/Cargo.toml user/display/src/main.rs
	@mkdir -p out/arm64 target/build/user-display-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/display && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-display-arm64; \
	    cp $(ROOT)/target/build/user-display-arm64/arm64-capax/release/capax-display-service $(ROOT)/out/arm64/display.elf

$(INPUT_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/input/Cargo.toml user/input/src/main.rs
	@mkdir -p out/arm64 target/build/user-input-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/input && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-input-arm64; \
	    cp $(ROOT)/target/build/user-input-arm64/arm64-capax/release/capax-input-service $(ROOT)/out/arm64/input.elf

$(TERMINAL_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/terminal/Cargo.toml user/terminal/src/main.rs user/terminal/src/font8x16.rs
	@mkdir -p out/arm64 target/build/user-terminal-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/terminal && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features posix-shell --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-terminal-arm64; \
	    cp $(ROOT)/target/build/user-terminal-arm64/arm64-capax/release/capax-terminal-service $(ROOT)/out/arm64/terminal.elf

$(DESKTOP_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/terminal/Cargo.toml user/terminal/src/main.rs user/terminal/src/font8x16.rs
	@mkdir -p out/arm64 target/build/user-desktop-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/terminal && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features desktop,posix-shell --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-desktop-arm64; \
	    cp $(ROOT)/target/build/user-desktop-arm64/arm64-capax/release/capax-terminal-service $(ROOT)/out/arm64/desktop.elf

$(DEVICE_MANAGER_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/device-manager/Cargo.toml user/device-manager/src/main.rs
	@mkdir -p out/arm64 target/build/user-device-manager-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/device-manager && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-device-manager-arm64; \
	    cp $(ROOT)/target/build/user-device-manager-arm64/arm64-capax/release/capax-device-manager $(ROOT)/out/arm64/device-manager.elf

$(BLOCK_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/block-service/Cargo.toml user/block-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-block-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/block-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-block-arm64; \
	    cp $(ROOT)/target/build/user-block-arm64/arm64-capax/release/capax-block-service $(ROOT)/out/arm64/block.elf

$(FS_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/fs-service/Cargo.toml user/fs-service/src/main.rs \
                    $(FS_VENDOR_SOURCES)
	@mkdir -p out/arm64 target/build/user-fs-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/fs-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-fs-arm64; \
	    cp $(ROOT)/target/build/user-fs-arm64/arm64-capax/release/capax-fs-service $(ROOT)/out/arm64/fs.elf

$(NET_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/net-service/Cargo.toml user/net-service/src/main.rs $(NET_VENDOR_SOURCES)
	@mkdir -p out/arm64 target/build/user-net-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/net-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-net-arm64; \
	    cp $(ROOT)/target/build/user-net-arm64/arm64-capax/release/capax-net-service $(ROOT)/out/arm64/net.elf

$(AUDIO_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/virtio/Cargo.toml user/virtio/src/lib.rs \
                    user/audio-service/Cargo.toml user/audio-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-audio-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/audio-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-audio-arm64; \
	    cp $(ROOT)/target/build/user-audio-arm64/arm64-capax/release/capax-audio-service $(ROOT)/out/arm64/audio.elf

$(BLOCK_DISK_ARM64):
	@mkdir -p out/arm64
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/block.img","wb"); f.truncate(1048576); f.close()'

desktop-smoke: desktop-smoke-arm64

desktop-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@rm -f out/arm64/desktop.img out/arm64/desktop.ppm
	@$(FAT32) format --output $(ROOT)/out/arm64/desktop.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop.img \
	        --timeout 60 --script tools/desktop-smoke.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: desktop started" \
	        --expect "capax-fs: mounted" \
	        --expect "capax-fs: ready" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-terminal: out capax-sh: ready" \
	        --expect "saved" \
	        --expect "world" \
	        --expect "hello" \
	        --qmp-screendump out/arm64/desktop.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 320,10,16212f \
	        --expect-pixel 320,460,10161f \
	        --expect-pixel 500,50,22364f \
	        --expect-pixel 600,300,000000

desktop-mouse-smoke: desktop-mouse-smoke-arm64

desktop-mouse-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@rm -f out/arm64/desktop-mouse.img out/arm64/desktop-mouse.ppm
	@$(FAT32) format --output $(ROOT)/out/arm64/desktop-mouse.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --mouse --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop-mouse.img \
	        --timeout 60 --script tools/desktop-mouse-smoke.json \
	        --expect "capax-init: input device found" \
	        --expect "capax-init: second input device found" \
	        --expect "capax-init: pointer input started" \
	        --expect "capax-terminal: ready" \
	        --expect "mouse" \
	        --expect "capax-sh: ready" \
	        --qmp-screendump out/arm64/desktop-mouse.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 320,10,16212f \
	        --expect-pixel 320,460,10161f \
	        --expect-pixel 500,50,22364f \
	        --expect-pixel 600,300,000000

desktop-posix-smoke: desktop-posix-smoke-arm64

desktop-posix-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@rm -f out/arm64/desktop-posix.img
	@$(FAT32) format --output $(ROOT)/out/arm64/desktop-posix.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop-posix.img \
	        --timeout 60 --script tools/desktop-posix-smoke.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: desktop started" \
	        --expect "capax-fs: mounted" \
	        --expect "capax-fs: ready" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-terminal: out capax-sh: ready" \
	        --expect "capax-terminal: out capax-sh> /" \
	        --expect "capax-args: 3 echoargs one two" \
	        --expect "capax: task exit code=0"

unix-demo: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64) tools/ppm_to_png.py
	@mkdir -p out/arm64
	@rm -f out/arm64/unix-demo.img out/arm64/unix-demo.ppm out/arm64/unix-demo.png
	@$(FAT32) format --output $(ROOT)/out/arm64/unix-demo.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd-desktop.img --block out/arm64/unix-demo.img \
	        --timeout 90 --script tools/unix-demo.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: desktop started" \
	        --expect "capax-terminal: out capax-sh: ready" \
	        --qmp-screendump out/arm64/unix-demo.ppm \
	        --expect-screen 640x480 > out/arm64/unix-demo.log
	@$(PYTHON) tools/ppm_to_png.py out/arm64/unix-demo.ppm out/arm64/unix-demo.png
	@echo "unix demo screenshot: out/arm64/unix-demo.png"

fs-exec-demo: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64) $(ROOTFS_IMAGE_ARM64) tools/ppm_to_png.py
	@mkdir -p out/arm64
	@rm -f out/arm64/fs-exec-demo.img out/arm64/fs-exec-demo.ppm out/arm64/fs-exec-demo.png
	@cp $(ROOTFS_IMAGE_ARM64) out/arm64/fs-exec-demo.img
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd-desktop.img --block out/arm64/fs-exec-demo.img \
	        --timeout 90 --script tools/fs-exec-demo.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: desktop started" \
	        --expect "capax-terminal: out capax-sh: ready" \
	        --expect "capax-fs-exec: arg=one" \
	        --expect "from-bin-sh" \
	        --expect "capax-hello: hello from C" \
	        --qmp-screendump out/arm64/fs-exec-demo.ppm \
	        --expect-screen 640x480 > out/arm64/fs-exec-demo.log
	@$(PYTHON) tools/ppm_to_png.py out/arm64/fs-exec-demo.ppm out/arm64/fs-exec-demo.png
	@echo "fs exec demo screenshot: out/arm64/fs-exec-demo.png"

apps-demo: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64) $(ROOTFS_IMAGE_ARM64) tools/ppm_to_png.py
	@mkdir -p out/arm64
	@rm -f out/arm64/apps-demo.img out/arm64/apps-demo.ppm out/arm64/apps-demo.png out/arm64/apps-launch.ppm out/arm64/apps-launch.png
	@cp $(ROOTFS_IMAGE_ARM64) out/arm64/apps-demo.img
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --mouse --initrd out/arm64/initrd-desktop.img --block out/arm64/apps-demo.img \
	        --timeout 60 --script tools/apps-demo.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: desktop started" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-terminal: launchpad open" \
	        --expect "capax-terminal: catalog apps=3" \
	        --qmp-screendump out/arm64/apps-demo.ppm \
	        --expect-screen 640x480 > out/arm64/apps-demo.log
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --mouse --initrd out/arm64/initrd-desktop.img --block out/arm64/apps-demo.img \
	        --timeout 60 --script tools/apps-launch-demo.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: desktop started" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-terminal: launchpad launch About" \
	        --expect "Bundle: /Applications/ABOUT.APP" \
	        --qmp-screendump out/arm64/apps-launch.ppm \
	        --expect-screen 640x480 > out/arm64/apps-launch.log
	@$(PYTHON) tools/ppm_to_png.py out/arm64/apps-demo.ppm out/arm64/apps-demo.png
	@$(PYTHON) tools/ppm_to_png.py out/arm64/apps-launch.ppm out/arm64/apps-launch.png
	@echo "applications demo screenshots: out/arm64/apps-demo.png, out/arm64/apps-launch.png"

userland-demo: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64) $(ROOTFS_IMAGE_ARM64)
	@mkdir -p out/arm64
	@if [ ! -f out/arm64/userland-demo.img ]; then cp $(ROOTFS_IMAGE_ARM64) out/arm64/userland-demo.img; fi
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --initrd out/arm64/initrd-desktop.img --block out/arm64/userland-demo.img --visual --mouse --interactive

userland-demo-reset:
	@rm -f out/arm64/userland-demo.img
	@echo "userland demo disk will be initialized from rootfs.img on next run"

rootfs-image-arm64: $(ROOTFS_IMAGE_ARM64)

desktop-demo: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64)
	@mkdir -p out/arm64
	@$(FAT32) format --output $(ROOT)/out/arm64/desktop-demo.img --size-mb $(FAT32_SIZE_MB) --if-needed
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --initrd out/arm64/initrd-desktop.img --block out/arm64/desktop-demo.img --visual --mouse --interactive

m4c-audio-smoke: m4c-audio-smoke-arm64

m4c-audio-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/audio-tone.wav
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --audio --audio-backend 'wav,path=out/arm64/audio-tone.wav' --timeout 25 \
	        --expect "capax-init: audio device found" \
	        --expect "capax-init: audio started" \
	        --expect "capax-audio: start" \
	        --expect "capax-audio: virtio mmio ok" \
	        --expect "capax-audio: streams 2" \
	        --expect "capax-audio: queues ok" \
	        --expect "capax-audio: params ok" \
	        --expect "capax-audio: prepare ok" \
	        --expect "capax-audio: start ok" \
	        --expect "capax-audio: tone ok" \
	        --expect "capax-audio: stop ok" \
	        --expect "capax-audio: release ok" \
	        --expect "capax-audio: ready"
	@$(PYTHON) -c 'import wave,struct; w=wave.open("$(ROOT)/out/arm64/audio-tone.wav","rb"); assert w.getnchannels()==2 and w.getsampwidth()==2, (w.getnchannels(),w.getsampwidth()); data=w.readframes(w.getnframes()); samples=struct.unpack("<%dh" % (len(data)//2), data); assert w.getnframes()>10000 and max(samples)>1000 and min(samples)<-1000, (w.getnframes(),min(samples),max(samples)); print("capax-audio: wav host verify ok", w.getnframes(), "frames")'

m4c-audio-demo: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --initrd out/arm64/initrd.img --audio --audio-backend $(AUDIO_BACKEND) --interactive

m4c-net-smoke: m4c-net-smoke-arm64

m4c-net-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --net --timeout 20 \
	        --expect "capax-init: net device found" \
	        --expect "capax-init: net started" \
	        --expect "capax-net: start" \
	        --expect "capax-net: virtio mmio ok" \
	        --expect "capax-net: rx/tx queues ok" \
	        --expect "capax-net: mac " \
	        --expect "capax-net: stack ready" \
	        --expect "capax-net: dhcp " \
	        --expect "capax-net: io ok"

m4b-fs-demo: init-smoke-build-arm64
	@mkdir -p out/arm64
	@$(FAT32) format --output $(ROOT)/out/arm64/fs-demo.img --size-mb $(FAT32_SIZE_MB) --if-needed
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --initrd out/arm64/initrd.img --block out/arm64/fs-demo.img --visual --interactive

m4b-fs-smoke: m4b-fs-smoke-arm64

m4b-fs-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/block.img out/arm64/fs-terminal.ppm
	@$(FAT32) format --output $(ROOT)/out/arm64/block.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/block.img \
	        --timeout 60 --script tools/fs-terminal-smoke.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-fs: mounted" \
	        --expect "capax-fs: ready" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-sh: ready" \
	        --expect "saved" \
	        --expect "world" \
	        --expect "hello" \
	        --qmp-screendump out/arm64/fs-terminal.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 630,470,000000
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/block.img \
	        --timeout 60 --script tools/fs-terminal-reboot.json \
	        --expect "capax-fs: mounted" \
	        --expect "capax-sh: ready" \
	        --expect "world" \
	        --expect "hello"
	@$(FAT32) verify out/arm64/block.img hello --contains "world"
	@$(FAT32) verify out/arm64/block.img docs/note --contains "hello2"
	@$(FAT32) verify out/arm64/block.img this-is-a-long-file-name-that-exceeds-fifty-two-bytes.txt --contains "hello3"
	@echo "capax-fs: host FAT32 image verify ok"

m4b-fs-ext4-smoke: m4b-fs-ext4-smoke-arm64

m4b-fs-ext4-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/block-ext4.img out/arm64/fs-terminal-ext4.ppm
	@$(EXT4_MKFS) $(EXT4_MKFS_FLAGS) $(ROOT)/out/arm64/block-ext4.img $(EXT4_SIZE_MB)M
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/block-ext4.img \
	        --timeout 90 --script tools/fs-terminal-smoke.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-fs: mounted" \
	        --expect "capax-fs: ready" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-sh: ready" \
	        --expect "saved" \
	        --expect "world" \
	        --expect "hello" \
	        --qmp-screendump out/arm64/fs-terminal-ext4.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 630,470,000000
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/block-ext4.img \
	        --timeout 90 --script tools/fs-terminal-reboot.json \
	        --expect "capax-fs: mounted" \
	        --expect "capax-sh: ready" \
	        --expect "world" \
	        --expect "hello"
	@echo "capax-fs: ext4 persistence verified through reboot"

m4b-block-smoke: m4b-block-smoke-arm64

m4b-block-smoke-arm64: init-smoke-build-arm64 $(BLOCK_DISK_ARM64)
	@$(PYTHON) -c 'f=open("$(ROOT)/out/arm64/block.img","wb"); f.truncate(1048576); f.close()'
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/block.img \
	        --timeout 20 --expect "capax-init: block device found" \
	        --expect "capax-init: block started" \
	        --expect "capax-block: start" \
	        --expect "capax-block: virtio mmio ok" \
	        --expect "capax-block: queue ok" \
	        --expect "capax-block: capacity 2048" \
	        --expect "capax-block: write ok" \
	        --expect "capax-block: read ok" \
	        --expect "capax-block: io ok" \
	        --expect "capax-block: ready"
	@$(PYTHON) -c 'off=2047*512; d=open("$(ROOT)/out/arm64/block.img","rb").read(off+16); exp=bytes(((i & 0xff) ^ 0x5a) for i in range(16)); assert d[off:off+16] == exp, d[off:off+16].hex(); print("capax-block: host image verify ok")'

$(POSIX_UTIL_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/posix/include/fcntl.h user/posix/include/dirent.h user/posix/include/sys/stat.h user/posix/examples/u.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/u.c

$(POSIX_UTIL_FULL_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/posix/include/fcntl.h user/posix/include/dirent.h user/posix/include/sys/stat.h user/posix/examples/u.c user/posix/examples/u_full.c user/posix/examples/u_extra.inc targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/u_full.c

$(POSIX_SHELL_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/fcntl.h user/posix/include/dirent.h user/posix/include/capax.h user/posix/include/string.h user/posix/include/signal.h user/posix/include/pthread.h user/posix/include/poll.h user/posix/include/sys/poll.h user/posix/include/sys/select.h user/posix/include/sys/time.h user/posix/include/stdlib.h user/posix/include/stdio.h user/posix/include/stdarg.h user/posix/include/errno.h user/posix/examples/sh.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/sh.c

$(POSIX_DIR_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/fcntl.h user/posix/include/sys/stat.h user/posix/examples/dir.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/dir.c

$(POSIX_STDIN_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/examples/stdin.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/stdin.c

$(POSIX_CFILE_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/fcntl.h user/posix/examples/file.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/file.c

$(POSIX_NET_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/sys/socket.h user/posix/include/netinet/in.h user/posix/include/arpa/inet.h user/posix/examples/nettest.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/nettest.c

$(POSIX_TIMER_ELF): tools/capax-cc user/posix/libc.c user/posix/include/time.h user/posix/include/unistd.h user/posix/examples/timertest.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/timertest.c

$(POSIX_PERF_ELF): tools/capax-cc user/posix/libc.c user/posix/include/capax.h user/posix/include/fcntl.h user/posix/include/sys/socket.h user/posix/include/sys/wait.h user/posix/include/time.h user/posix/include/unistd.h user/posix/examples/perftest.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/perftest.c

$(POSIX_PERF_QUICK_ELF): tools/capax-cc user/posix/libc.c user/posix/include/capax.h user/posix/include/fcntl.h user/posix/include/sys/socket.h user/posix/include/sys/wait.h user/posix/include/time.h user/posix/include/unistd.h user/posix/examples/perftest.c user/posix/examples/perftest_quick.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/perftest_quick.c

$(POSIX_SERVICE_IMAGE_ARM64): target/sysroot/arm64-capax/.stamp targets/arm64-user.ld \
                    user/runtime/Cargo.toml user/runtime/src/lib.rs \
                    user/posix-service/Cargo.toml user/posix-service/src/main.rs
	@mkdir -p out/arm64 target/build/user-posix-arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64-user.ld"; \
	    cd $(ROOT)/user/posix-service && CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --target $(ROOT)/targets/arm64-capax.json \
	        --target-dir $(ROOT)/target/build/user-posix-arm64; \
	    cp $(ROOT)/target/build/user-posix-arm64/arm64-capax/release/capax-posix-service $(ROOT)/out/arm64/posix.elf

$(POSIX_HELLO_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/signal.h user/posix/include/string.h user/posix/examples/hello.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/hello.c

$(POSIX_PORTCHECK_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/signal.h user/posix/include/string.h user/posix/include/pthread.h user/posix/include/stdio.h user/posix/include/stdlib.h user/posix/include/fcntl.h user/posix/include/dirent.h user/posix/include/sys/stat.h user/posix/include/sys/wait.h user/posix/examples/portcheck.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/portcheck.c

$(POSIX_FSHELLO_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/posix/examples/fshello.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/posix/examples/fshello.c

$(POSIX_ABOUT_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/posix/include/stdlib.h user/apps/about/main.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/apps/about/main.c

$(POSIX_CALC_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/apps/calc/main.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/apps/calc/main.c

$(POSIX_NOTES_ELF): tools/capax-cc user/posix/libc.c user/posix/include/unistd.h user/posix/include/string.h user/posix/include/fcntl.h user/apps/notes/main.c targets/arm64-user-c.ld
	@mkdir -p out/arm64
	@CAPAX_LD=$(RUST_LD) $(ROOT)/tools/capax-cc -o $@ user/apps/notes/main.c

$(ROOTFS_IMAGE_ARM64): $(POSIX_FSHELLO_ELF) $(POSIX_HELLO_ELF) $(POSIX_SHELL_ELF) $(POSIX_ABOUT_ELF) $(POSIX_CALC_ELF) $(POSIX_NOTES_ELF) user/apps/about/Info.capax user/apps/calc/Info.capax user/apps/notes/Info.capax tools/fat32.py
	@$(FAT32) format --output $@ --size-mb $(FAT32_SIZE_MB)
	@$(FAT32) write $@ /bin/fshello --from $(POSIX_FSHELLO_ELF)
	@$(FAT32) write $@ /bin/hello --from $(POSIX_HELLO_ELF)
	@$(FAT32) write $@ /bin/sh --from $(POSIX_SHELL_ELF)
	@$(FAT32) write $@ /Applications/About.app/Contents/Info.capax --from user/apps/about/Info.capax
	@$(FAT32) write $@ /Applications/About.app/Contents/MacOS/about --from $(POSIX_ABOUT_ELF)
	@$(FAT32) write $@ /Applications/Calc.app/Contents/Info.capax --from user/apps/calc/Info.capax
	@$(FAT32) write $@ /Applications/Calc.app/Contents/MacOS/calc --from $(POSIX_CALC_ELF)
	@$(FAT32) write $@ /Applications/Notes.app/Contents/Info.capax --from user/apps/notes/Info.capax
	@$(FAT32) write $@ /Applications/Notes.app/Contents/MacOS/notes --from $(POSIX_NOTES_ELF)
	@$(FAT32) mkdir $@ /Users/Shared

$(INITRD_IMAGE_ARM64): $(INIT_IMAGE_ARM64) $(CHILD_IMAGE_ARM64) $(CONSOLE_IMAGE_ARM64) $(SHELL_IMAGE_ARM64) $(POSIX_LAUNCHER_ARM64) $(SHARED_IMAGE_ARM64) $(NOTIFIER_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64) $(EXECSTRESS_IMAGE_ARM64) $(DISPLAY_IMAGE_ARM64) $(INPUT_IMAGE_ARM64) $(TERMINAL_IMAGE_ARM64) $(POSIX_HELLO_ELF) $(POSIX_CFILE_ELF) $(POSIX_STDIN_ELF) $(POSIX_DIR_ELF) $(POSIX_SHELL_ELF) $(POSIX_UTIL_FULL_ELF) $(POSIX_NET_ELF) $(POSIX_TIMER_ELF) $(POSIX_PERF_ELF) $(POSIX_PERF_QUICK_ELF) $(POSIX_PORTCHECK_ELF) $(POSIX_HELLO_ELF) $(POSIX_CFILE_ELF) $(POSIX_STDIN_ELF) $(POSIX_SERVICE_IMAGE_ARM64) tools/make_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/arm64/initrd.img \
	        init=$(ROOT)/out/arm64/init.elf child=$(ROOT)/out/arm64/child.elf \
	        console=$(ROOT)/out/arm64/console.elf shell=$(ROOT)/out/arm64/shell.elf poshell=$(ROOT)/out/arm64/poshell.elf \
	        shared=$(ROOT)/out/arm64/shared.elf notifier=$(ROOT)/out/arm64/notifier.elf \
	        device-manager=$(ROOT)/out/arm64/device-manager.elf block=$(ROOT)/out/arm64/block.elf \
	        fs=$(ROOT)/out/arm64/fs.elf net=$(ROOT)/out/arm64/net.elf \
	        audio=$(ROOT)/out/arm64/audio.elf \
	        execstress=$(ROOT)/out/arm64/execstress.elf display=$(ROOT)/out/arm64/display.elf \
	        input=$(ROOT)/out/arm64/input.elf terminal=$(ROOT)/out/arm64/terminal.elf \
	        hello=$(ROOT)/out/arm64/hello.elf cfiletest=$(ROOT)/out/arm64/cfiletest.elf \
	        stdintest=$(ROOT)/out/arm64/stdintest.elf dirtest=$(ROOT)/out/arm64/dirtest.elf \
	        sh=$(ROOT)/out/arm64/sh.elf u=$(ROOT)/out/arm64/u-full.elf nettest=$(ROOT)/out/arm64/nettest.elf timertest=$(ROOT)/out/arm64/timertest.elf perftest=$(ROOT)/out/arm64/perftest.elf perfquick=$(ROOT)/out/arm64/perfquick.elf portcheck=$(ROOT)/out/arm64/portcheck.elf posix=$(ROOT)/out/arm64/posix.elf

$(INITRD_NATIVE_IMAGE_ARM64): $(INIT_IMAGE_ARM64) $(CHILD_IMAGE_ARM64) $(CONSOLE_IMAGE_ARM64) \
                           $(SHELL_IMAGE_ARM64) $(SHARED_IMAGE_ARM64) $(NOTIFIER_IMAGE_ARM64) \
                           $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) \
                           $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64) $(EXECSTRESS_IMAGE_ARM64) \
                           $(DISPLAY_IMAGE_ARM64) $(INPUT_IMAGE_ARM64) $(TERMINAL_IMAGE_ARM64) \
                           tools/make_initrd.py tools/check_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/arm64/initrd-native.img \
	        init=$(ROOT)/out/arm64/init.elf child=$(ROOT)/out/arm64/child.elf \
	        console=$(ROOT)/out/arm64/console.elf shell=$(ROOT)/out/arm64/shell.elf \
	        shared=$(ROOT)/out/arm64/shared.elf notifier=$(ROOT)/out/arm64/notifier.elf \
	        device-manager=$(ROOT)/out/arm64/device-manager.elf block=$(ROOT)/out/arm64/block.elf \
	        fs=$(ROOT)/out/arm64/fs.elf net=$(ROOT)/out/arm64/net.elf \
	        audio=$(ROOT)/out/arm64/audio.elf execstress=$(ROOT)/out/arm64/execstress.elf \
	        display=$(ROOT)/out/arm64/display.elf input=$(ROOT)/out/arm64/input.elf terminal=$(ROOT)/out/arm64/terminal.elf
	@$(PYTHON) tools/check_initrd.py --image $(ROOT)/out/arm64/initrd-native.img \
	        --require init --require shell --require console --forbid posix --forbid sh --forbid u \
	        --forbid hello --forbid cfiletest --forbid stdintest --forbid dirtest --forbid nettest --forbid timertest

initrd-native-image-arm64: $(INITRD_NATIVE_IMAGE_ARM64)

native-smoke: native-smoke-arm64

native-smoke-arm64: init-smoke-kernel-arm64 $(INITRD_NATIVE_IMAGE_ARM64)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd-native.img --script tools/native-shell-smoke.json \
	        --timeout 20 \
	        --expect "capax: boot OK" --expect "capax-init: services started" \
	        --expect "capax-shell: ready" --expect "capax-shell: bye" \
	        --expect "capax-init: shell exit=42"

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

$(INITRD_DESKTOP_IMAGE_ARM64): $(INIT_DESKTOP_IMAGE_ARM64) $(CHILD_IMAGE_ARM64) $(CONSOLE_IMAGE_ARM64) $(SHELL_IMAGE_ARM64) $(POSIX_LAUNCHER_ARM64) $(SHARED_IMAGE_ARM64) $(NOTIFIER_IMAGE_ARM64) $(DEVICE_MANAGER_IMAGE_ARM64) $(BLOCK_IMAGE_ARM64) $(FS_IMAGE_ARM64) $(NET_IMAGE_ARM64) $(AUDIO_IMAGE_ARM64) $(EXECSTRESS_IMAGE_ARM64) $(DISPLAY_IMAGE_ARM64) $(INPUT_IMAGE_ARM64) $(TERMINAL_IMAGE_ARM64) $(DESKTOP_IMAGE_ARM64) $(POSIX_HELLO_ELF) $(POSIX_CFILE_ELF) $(POSIX_STDIN_ELF) $(POSIX_DIR_ELF) $(POSIX_SHELL_ELF) $(POSIX_UTIL_FULL_ELF) $(POSIX_SERVICE_IMAGE_ARM64) tools/make_initrd.py
	@$(PYTHON) tools/make_initrd.py --output $(ROOT)/out/arm64/initrd-desktop.img \
	        init=$(ROOT)/out/arm64/init-desktop.elf child=$(ROOT)/out/arm64/child.elf \
	        console=$(ROOT)/out/arm64/console.elf shell=$(ROOT)/out/arm64/shell.elf poshell=$(ROOT)/out/arm64/poshell.elf \
	        shared=$(ROOT)/out/arm64/shared.elf notifier=$(ROOT)/out/arm64/notifier.elf \
	        device-manager=$(ROOT)/out/arm64/device-manager.elf block=$(ROOT)/out/arm64/block.elf \
	        fs=$(ROOT)/out/arm64/fs.elf net=$(ROOT)/out/arm64/net.elf \
	        audio=$(ROOT)/out/arm64/audio.elf execstress=$(ROOT)/out/arm64/execstress.elf \
	        display=$(ROOT)/out/arm64/display.elf input=$(ROOT)/out/arm64/input.elf \
	        terminal=$(ROOT)/out/arm64/terminal.elf desktop=$(ROOT)/out/arm64/desktop.elf \
	        hello=$(ROOT)/out/arm64/hello.elf cfiletest=$(ROOT)/out/arm64/cfiletest.elf \
	        stdintest=$(ROOT)/out/arm64/stdintest.elf dirtest=$(ROOT)/out/arm64/dirtest.elf \
	        sh=$(ROOT)/out/arm64/sh.elf u=$(ROOT)/out/arm64/u-full.elf posix=$(ROOT)/out/arm64/posix.elf

initrd-desktop: initrd-desktop-image-arm64

initrd-desktop-image-arm64: $(INITRD_DESKTOP_IMAGE_ARM64)

h618-build: target/sysroot/arm64-capax/.stamp targets/arm64.ld
	@mkdir -p $(H618_DIR)
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features board-h618 --target $(ROOT)/targets/arm64-capax.json \
	        -p capax-kernel --target-dir $(ROOT)/target/build/h618; \
	    cp target/build/h618/arm64-capax/release/capax-kernel $(H618_DIR)/capax.elf
	@$(PYTHON) tools/h618/elf_to_bin.py --input $(H618_DIR)/capax.elf --output $(H618_DIR)/capax.bin
	@for size in 1g 2g 4g; do \
	    $(DTC) -I dts -O dtb -o $(H618_DIR)/capax-h618-$$size.dtb -i tools/h618 tools/h618/capax-h618-$$size.dts; \
	done
	@cp tools/h618/boot.cmd $(H618_DIR)/boot.cmd
	@cp tools/h618/boot.scr $(H618_DIR)/boot.scr

h618-serial-build: target/sysroot/arm64-capax/.stamp targets/arm64.ld $(H618_INITRD)
	@mkdir -p $(H618_DIR) $(H618_SERIAL_DTB_DIR)
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features board-h618,init-smoke --target $(ROOT)/targets/arm64-capax.json \
	        -p capax-kernel --target-dir $(ROOT)/target/build/h618-init; \
	    cp target/build/h618-init/arm64-capax/release/capax-kernel $(H618_SERIAL_KERNEL_ELF)
	@$(PYTHON) tools/h618/elf_to_bin.py --input $(H618_SERIAL_KERNEL_ELF) --output $(H618_SERIAL_KERNEL_BIN)
	@$(PYTHON) -c 'src=open("$(H618_INITRD)","rb").read(); assert len(src)<=0x80000; open("$(H618_SERIAL_INITRD)","wb").write(src+b"\0"*(0x80000-len(src)))'
	@for size in 1g 2g 4g; do \
	    $(DTC) -I dts -O dtb -o $(H618_SERIAL_DTB_DIR)/capax-h618-$$size.dtb -i tools/h618 tools/h618/capax-h618-serial-$$size.dts; \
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
	        --output out/h618/capax-h618-serial-sd.img

h618-sd: h618-check h618-firmware
	@$(PYTHON) tools/h618/make_sd_image.py --uboot out/h618/firmware/u-boot-sunxi-with-spl.bin \
	        --kernel out/h618/capax.bin --dtb-dir out/h618 --bootscr out/h618/boot.scr \
	        --output out/h618/capax-h618-sd.img

h618-firmware:
	@H618_FIRMWARE_WORK=$(ROOT)/target/h618/firmware $(ROOT)/tools/h618/build_firmware.sh

h618-check: h618-build
	@$(PYTHON) tools/h618/check_artifacts.py --elf $(H618_KERNEL_ELF) --bin $(H618_KERNEL_BIN) \
	        --dtb-dir $(H618_DIR) --boot $(H618_DIR)/boot.cmd --bootscr $(H618_DIR)/boot.scr

m4a-probe-smoke: m4a-probe-smoke-arm64

m4a-probe-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --timeout 15 \
	        --expect "capax-init: device probe done" \
	        --expect "capax-init: gpu device found" \
	        --expect "capax-init: input device found" \
	        --expect "capax-init: device irq path ok" \
	        --expect "capax-init: dma buffer mapping ok" \
	        --expect "capax-init: surface mapping ok" \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started"

m4a-display-smoke: m4a-display-smoke-arm64

m4a-display-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/display.ppm
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --gpu-only --initrd out/arm64/initrd.img --timeout 20 \
	        --expect "capax-init: gpu device found" \
	        --expect "capax-init: display started" \
	        --expect "capax-display: start" \
	        --expect "capax-display: virtio mmio ok" \
	        --expect "capax-display: queue ok" \
	        --expect "capax-display: irq ok" \
	        --expect "capax-display: display info 640x480" \
	        --expect "capax-display: resource ok" \
	        --expect "capax-display: backing ok" \
	        --expect "capax-display: scanout ok" \
	        --expect "capax-display: transfer ok" \
	        --expect "capax-display: flush ok" \
	        --expect "capax-display: test pattern ready" \
	        --qmp-screendump out/arm64/display.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 10,10,ff0000 \
	        --expect-pixel 630,10,00ff00 \
	        --expect-pixel 10,470,0000ff \
	        --expect-pixel 630,470,ffffff

m4a-input-smoke: m4a-input-smoke-arm64

m4a-input-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --timeout 20 \
	        --script tools/input-smoke.json \
	        --expect "capax-init: input device found" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-input: start" \
	        --expect "capax-input: virtio mmio ok" \
	        --expect "capax-input: queue ok" \
	        --expect "capax-input: ready" \
	        --expect "capax-input: irq ok" \
	        --expect "capax-input: key type=1 code=30 value=1" \
	        --expect "capax-input: key type=1 code=30 value=0"

m4a-terminal-smoke: m4a-terminal-smoke-arm64

m4a-terminal-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/terminal.ppm out/arm64/terminal.img
	@$(FAT32) format --output $(ROOT)/out/arm64/terminal.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/terminal.img --timeout 30 \
	        --script tools/terminal-posix-smoke.json \
	        --expect "capax-init: display started" \
	        --expect "capax-init: input started" \
	        --expect "capax-init: terminal started" \
	        --expect "capax-terminal: start" \
	        --expect "capax-terminal: surface 640x480" \
	        --expect "capax-terminal: ready" \
	        --expect "capax-sh: ready" \
	        --expect "capax-sh builtins:" \
	        --expect "terminal-ok" \
	        --qmp-screendump out/arm64/terminal.ppm \
	        --expect-screen 640x480 \
	        --expect-pixel 2,4,ffffff \
	        --expect-pixel 630,470,000000

init-smoke: init-smoke-arm64

init-smoke-kernel-arm64: build-arm64
	@mkdir -p out/arm64
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/arm64-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/arm64.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_ARM64_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features init-smoke \
	        --target targets/arm64-capax.json -p capax-kernel \
	        --target-dir target/build/arm64-init; \
	    cp target/build/arm64-init/arm64-capax/release/capax-kernel out/arm64/capax-kernel-init-smoke

init-smoke-build-arm64: init-smoke-kernel-arm64 $(INITRD_IMAGE_ARM64)

init-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img \
	        --expect "capax: capability self-test ok" \
	        --expect "capax: ipc self-test ok" --expect "capax: vm self-test ok" \
	        --expect "capax: capability-transfer self-test ok" \
	        --expect "capax: device self-test ok" \
	        --expect "capax: dma self-test ok" \
	        --expect "capax: device irq self-test ok" \
	        --expect "capax: process self-test ok" \
	        --expect "capax: shared-memory self-test ok" --expect "capax: init starting" \
	        --expect "capax-init: hello" --expect "capax-init: shared memory ok" \
	        --expect "capax-init: spawned child" \
	        --expect "capax-init: notification wait ok" \
	        --expect "capax-init: capability transfer ok" \
	        --expect "capax-init: device manager started" \
	        --expect "capax-dmanager: ready" \
	        --expect "capax-init: device probe done" \
	        --expect "capax-init: device irq path ok" \
	        --expect "capax-init: dma buffer mapping ok" \
	        --expect "capax-init: surface mapping ok" \
	        --expect "capax-child: hello" --expect "capax-init: child exit=7" \
	        --expect "capax: task exit code=7" \
	        --expect "capax-init: services started" \
	        --expect "capax-console: ready" --expect "capax-shell: ready" \
	        --expect "capax> "

shell-smoke: shell-smoke-arm64

shell-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/shell-smoke.json \
	        --timeout 15 \
	        --expect "capax: boot OK" --expect "capax: init starting" \
	        --expect "capax-init: hello" --expect "capax-init: spawned child" \
	        --expect "capax-child: hello" --expect "capax-init: child exit=7" \
	        --expect "capax-init: services started" --expect "capax-console: ready" \
	        --expect "capax-shell: ready" \
	        --expect "commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit" \
	        --expect "hello-shell" --expect "exit 7" \
	        --expect "capax-shell: bye" --expect "capax-init: shell exit=42" \
	        --expect "capax: task exit code=42" --expect "capax: task exit code=0"

posix-hello-build: $(POSIX_HELLO_ELF)
	@echo "posix-hello: built $(POSIX_HELLO_ELF)"

posix-hello-smoke: posix-hello-smoke-arm64

posix-hello-smoke-arm64: init-smoke-build-arm64 $(POSIX_HELLO_ELF)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/posix-hello-smoke.json \
	        --timeout 15 \
	        --expect "capax: boot OK" --expect "capax-init: services started" \
	        --expect "capax-console: ready" --expect "capax-shell: ready" \
	        --expect "capax-hello: hello from C" --expect "exit 0"

PERF_ACCEL ?= hvf

perf-harness-smoke: perf-harness-smoke-arm64

perf-harness-smoke-arm64: init-smoke-build-arm64 $(POSIX_PERF_QUICK_ELF)
	@rm -f out/arm64/posix-perf.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-perf.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-perf.img --net \
	        --accel tcg --timeout 90 --script tools/perf-harness-smoke.json \
	        --expect "capax-net: dhcp " --expect "capax-fs: mounted" \
	        --expect "capax-posix: ready" --expect "capax-shell: ready" \
	        --expect "capax-perf: getpid" --expect "capax-perf: done"

perf-baseline: perf-baseline-arm64

perf-baseline-arm64: init-smoke-build-arm64 $(POSIX_PERF_ELF)
	@rm -f out/arm64/posix-perf.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-perf.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-perf.img --net \
	        --accel $(PERF_ACCEL) --timeout 120 --script tools/perf-baseline.json \
	        --expect "capax-net: dhcp " --expect "capax-fs: mounted" \
	        --expect "capax-posix: ready" --expect "capax-shell: ready" \
	        --expect "capax-perf: getpid" --expect "capax-perf: done"

perf-hvf-check: perf-hvf-check-arm64

perf-hvf-check-arm64:
	@mkdir -p $(ROOT)/out/arm64
	@$(MAKE) perf-baseline-arm64 PERF_ACCEL=hvf > $(ROOT)/out/arm64/perf-hvf-latest.log 2>&1 || { tail -80 $(ROOT)/out/arm64/perf-hvf-latest.log; exit 1; }
	@$(PYTHON) tools/perf-gate.py $(ROOT)/out/arm64/perf-hvf-latest.log $(ROOT)/tools/perf-hvf-budgets.json
	@echo "capax-perf-gate: HVF performance budgets ok"

posix-timer-smoke: posix-timer-smoke-arm64

posix-timer-smoke-arm64: init-smoke-build-arm64 $(POSIX_TIMER_ELF)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/posix-timer-smoke.json \
	        --timeout 20 \
	        --expect "capax-shell: ready" --expect "capax-timer: ok" --expect "exit 0"

posix-tcp-server-smoke: posix-tcp-server-smoke-arm64

posix-tcp-server-smoke-arm64: init-smoke-build-arm64 $(POSIX_SHELL_ELF)
	@rm -f out/arm64/posix-tcp-server.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-tcp-server.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-tcp-server.img \
	        --net --hostfwd tcp:127.0.0.1:18081-:19002 \
	        --timeout 60 --script tools/posix-tcp-server-smoke.json \
	        --expect "capax-net: dhcp " --expect "capax-posix: ready" \
	        --expect "capax-shell: ready" --expect "capax-sh: ready" \
	        --expect "capax-nonblock: ok" --expect "capax-tcpserver: listening" --expect "capax-tcpserver: peer" \
	        --expect "capax-tcpserver: second" --expect "capax-tcpserver: ok"

posix-net-smoke: posix-net-smoke-arm64

posix-net-smoke-arm64: init-smoke-build-arm64 $(POSIX_NET_ELF)
	@rm -f out/arm64/posix-net.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-net.img --size-mb $(FAT32_SIZE_MB)
	@set -eu; \
	    $(PYTHON) tools/tcp-test-server.py 18080 >/tmp/capax-tcp-test-server.log 2>&1 & \
	    server=$$!; 	    trap 'kill $$server 2>/dev/null || true' EXIT; \
	    sleep 0.4; \
	    $(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-net.img --net \
	        --timeout 45 --script tools/posix-net-smoke.json \
	        --expect "capax-net: dhcp " --expect "capax-fs: mounted" \
	        --expect "capax-posix: ready" --expect "capax-shell: ready" \
	        --expect "capax-nettest: reply capax-net-ok" --expect "capax-nettest: sigpipe" --expect "capax-nettest: nosignal" --expect "capax-udptest: reply capax-udp"; \
	    status=$$?; kill $$server 2>/dev/null || true; wait $$server 2>/dev/null || true; exit $$status

posix-file-build: $(POSIX_CFILE_ELF)
	@echo "posix-file: built $(POSIX_CFILE_ELF)"

posix-file-smoke: posix-file-smoke-arm64

posix-file-smoke-arm64: init-smoke-build-arm64 $(POSIX_CFILE_ELF)
	@rm -f out/arm64/posix-file.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-file.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-file.img \
	        --timeout 45 --script tools/posix-file-smoke.json \
	        --expect "capax-fs: mounted" --expect "capax-fs: ready" \
	        --expect "capax-console: ready" --expect "capax-shell: ready" \
	        --expect "capax-cfile: read: capax-cfile: written from C" \
	        --expect "capax-rename: ok" --expect "capax-rename-replace: ok" \
	        --expect "capax-append: ok" --expect "exit 0"
	@$(FAT32) verify out/arm64/posix-file.img this-is-a-long-posix-file-name-after-rename.txt --contains "written from C"
	@echo "capax-cfile: host FAT32 image verify ok"

posix-file-ext4-smoke: posix-file-ext4-smoke-arm64

posix-file-ext4-smoke-arm64: init-smoke-build-arm64 $(POSIX_CFILE_ELF)
	@rm -f out/arm64/posix-file-ext4.img
	@$(EXT4_MKFS) $(EXT4_MKFS_FLAGS) $(ROOT)/out/arm64/posix-file-ext4.img $(EXT4_SIZE_MB)M
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-file-ext4.img \
	        --timeout 60 --script tools/posix-file-smoke.json \
	        --expect "capax-fs: mounted" --expect "capax-fs: ready" \
	        --expect "capax-console: ready" --expect "capax-shell: ready" \
	        --expect "capax-cfile: read: capax-cfile: written from C" \
	        --expect "capax-rename: ok" --expect "capax-rename-replace: ok" \
	        --expect "capax-append: ok" --expect "exit 0"

posix-stdin-smoke: posix-stdin-smoke-arm64

posix-stdin-smoke-arm64: init-smoke-build-arm64 $(POSIX_STDIN_ELF)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/posix-stdin-smoke.json \
	        --timeout 15 \
	        --expect "capax-console: ready" --expect "capax-shell: ready" \
	        --expect "capax-stdin: ready" --expect "capax-stdin: got: hello from stdin" \
	        --expect "exit 0"

posix-dir-smoke: posix-dir-smoke-arm64

posix-dir-smoke-arm64: init-smoke-build-arm64 $(POSIX_DIR_ELF)
	@rm -f out/arm64/posix-dir.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-dir.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-dir.img \
	        --timeout 45 --script tools/posix-dir-smoke.json \
	        --expect "capax-fs: mounted" --expect "capax-posix: ready" \
	        --expect "capax-shell: ready" --expect "capax-dir: cwd /this-is-a-long-directory-name-that-exceeds-fifty-two-bytes" \
	        --expect "capax-dir: ok" --expect "exit 0"

posix-dir-ext4-smoke: posix-dir-ext4-smoke-arm64

posix-dir-ext4-smoke-arm64: init-smoke-build-arm64 $(POSIX_DIR_ELF)
	@rm -f out/arm64/posix-dir-ext4.img
	@$(EXT4_MKFS) $(EXT4_MKFS_FLAGS) $(ROOT)/out/arm64/posix-dir-ext4.img $(EXT4_SIZE_MB)M
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-dir-ext4.img \
	        --timeout 90 --script tools/posix-dir-smoke.json \
	        --expect "capax-fs: mounted" --expect "capax-posix: ready" \
	        --expect "capax-shell: ready" --expect "capax-dir: cwd /this-is-a-long-directory-name-that-exceeds-fifty-two-bytes" \
	        --expect "capax-dir: ok" --expect "exit 0"

posix-fs-exec-smoke: posix-fs-exec-smoke-arm64

posix-fs-exec-smoke-arm64: init-smoke-build-arm64 $(ROOTFS_IMAGE_ARM64)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block $(ROOTFS_IMAGE_ARM64) \
	        --timeout 60 --strip-task-exit --script tools/posix-fs-exec-smoke.json \
	        --expect "capax-posix: ready" --expect "capax-shell: ready" \
	        --expect "capax-fs: mounted" --expect "capax-fs: ready" \
	        --expect "capax-sh: ready" --expect "capax-fs-exec: hello" \
	        --expect "capax-fs-exec: arg=one" --expect "capax-fs-exec: arg=only" \
	        --expect "capax-fs-exec: arg=bar" --expect "from-bin-sh" \
	        --expect "sh-status=0" --expect "capax-hello: hello from C" \
	        --expect "FSHELLO" --expect "exit 0"

posix-apps-smoke: posix-apps-smoke-arm64

posix-apps-smoke-arm64: init-smoke-build-arm64 $(ROOTFS_IMAGE_ARM64)
	@cp $(ROOTFS_IMAGE_ARM64) out/arm64/apps-smoke.img
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/apps-smoke.img \
	        --timeout 90 --strip-task-exit --script tools/posix-apps-smoke.json \
	        --expect "capax-posix: ready" --expect "capax-shell: ready" \
	        --expect "capax-sh: ready" --expect "Applications:" \
	        --expect "@APP|About" --expect "Capax About" \
	        --expect "Hello 1.0" --expect "capax-hello: hello from C" \
	        --expect "saved" --expect "world" --expect "Note: " \
	        --expect "Saved to /Users/Shared/Notes.txt" --expect "calc> " \
	        --expect "14" --expect "exit 0"

desktop-apps-smoke: desktop-apps-smoke-arm64

desktop-apps-smoke-arm64: init-smoke-build-arm64 $(INITRD_DESKTOP_IMAGE_ARM64) $(ROOTFS_IMAGE_ARM64)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --mouse --initrd out/arm64/initrd-desktop.img --block $(ROOTFS_IMAGE_ARM64) \
	        --timeout 60 --script tools/desktop-apps-smoke.json \
	        --expect "capax-init: display started" --expect "capax-init: desktop started" \
	        --expect "capax-terminal: ready" --expect "capax-terminal: launchpad open" \
	        --expect "capax-terminal: catalog apps=3" --expect "capax-terminal: launchpad refresh" \
	        --expect "capax-terminal: launchpad launch About" \
	        --expect "Capax About" --expect "Bundle: /Applications/ABOUT.APP" \
	        --qmp-screendump out/arm64/desktop-apps.ppm --expect-screen 640x480

posix-shell-smoke: posix-shell-smoke-arm64

posix-shell-smoke-arm64: init-smoke-build-arm64 $(POSIX_SHELL_ELF)
	@rm -f out/arm64/posix-shell.img
	@$(FAT32) format --output $(ROOT)/out/arm64/posix-shell.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --block out/arm64/posix-shell.img \
	        --timeout 300 --strip-task-exit --script tools/posix-shell-smoke.json \
	        --expect "capax-posix: ready" --expect "capax-shell: ready" \
	        --expect "capax-sh: ready" --expect "capax-hello: hello from C" \
	        --expect "capax-args: 3 echoargs one two" \
	        --expect "capax-args: 3 echoargs exec ok" --expect "capax-exec: ok" \
	        --expect "capax-shmem: child wrote" --expect "capax-shmem: shared-ok" \
	        --expect "capax-fork: child marker=456" \
	        --expect "capax-fork: parent marker=123 status=7" \
	        --expect "capax-fork: cwd-ok" --expect "capax-fork: memory-ok" \
	        --expect "exit 0"

exec-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --initrd out/x86_64/initrd.img --script tools/exec-smoke.json \
	        --timeout 15 \
	        --expect "capax: boot OK" --expect "capax: init starting" \
	        --expect "capax-init: services started" --expect "capax-console: ready" \
	        --expect "capax-shell: ready" --expect "capax-child: hello" \
	        --expect "capax-init: shell exit=7" --expect "capax: task exit code=7" \
	        --expect "capax: task exit code=0"

m4a-terminal-scrollback-smoke: m4a-terminal-scrollback-smoke-arm64

m4a-terminal-scrollback-smoke-arm64: init-smoke-build-arm64
	@rm -f out/arm64/terminal-scroll.img
	@$(FAT32) format --output $(ROOT)/out/arm64/terminal-scroll.img --size-mb $(FAT32_SIZE_MB)
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/arm64/initrd.img --block out/arm64/terminal-scroll.img --timeout 30 \
	        --script tools/scrollback-posix-smoke.json \
	        --expect "capax-init: device manager started" \
	        --expect "capax-dmanager: ready" \
	        --expect "scroll-ready" \
	        --expect "capax-terminal: scrollback up" \
	        --expect "capax-terminal: scrollback down"

m4a-terminal-scrollback-smoke-x86_64: init-smoke-build-x86_64
	@$(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel-init-smoke \
	        --smoke --visual --initrd out/x86_64/initrd.img --timeout 30 \
	        --script tools/scrollback-smoke.json \
	        --expect "capax-init: device manager started" \
	        --expect "capax-dmanager: ready" \
	        --expect "capax-terminal: out scroll-ready" \
	        --expect "capax-terminal: scrollback up" \
	        --expect "capax-terminal: scrollback down"

exec-smoke: exec-smoke-arm64

exec-smoke-arm64: init-smoke-build-arm64
	@$(PYTHON) tools/qemu.py --target arm64 --kernel out/arm64/capax-kernel-init-smoke \
	        --smoke --initrd out/arm64/initrd.img --script tools/exec-smoke.json \
	        --timeout 15 \
	        --expect "capax: boot OK" --expect "capax: init starting" \
	        --expect "capax-init: services started" --expect "capax-console: ready" \
	        --expect "capax-shell: ready" --expect "capax-child: hello" \
	        --expect "capax-init: shell exit=7" --expect "capax: task exit code=7" \
	        --expect "capax: task exit code=0"

task-timer-smoke: $(TASK_TIMER_SMOKE_RUN_TARGETS)

$(TASK_TIMER_SMOKE_BUILD_TARGETS): task-timer-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-timer-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-timer; \
	    cp target/build/$*-task-timer/$*-capax/release/capax-kernel out/$*/capax-kernel-task-timer-smoke

$(TASK_TIMER_SMOKE_RUN_TARGETS): task-timer-smoke-%: task-timer-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-timer-smoke \
	        --smoke --expect "capax: task timer starting" \
	        --expect "capax-user: timer loop" --expect "capax: timer worker" \
	        --expect "capax: task exit code=42" --expect "capax: task idle" \
	        --require-regex '(?s)capax: timer worker.*capax: task exit code=42.*capax: task idle ticks=[1-9][0-9]*'

task-multi-smoke: $(TASK_MULTI_SMOKE_RUN_TARGETS)

$(TASK_MULTI_SMOKE_BUILD_TARGETS): task-multi-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-multi-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-multi; \
	    cp target/build/$*-task-multi/$*-capax/release/capax-kernel out/$*/capax-kernel-task-multi-smoke

$(TASK_MULTI_SMOKE_RUN_TARGETS): task-multi-smoke-%: task-multi-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-multi-smoke \
	        --smoke --expect "capax: task multi starting" \
	        --expect "capax-user: about to guard fault" \
	        --expect "capax: user guard-page fault" \
	        --expect "capax: task fault terminated" \
	        --expect "capax-user: hello" --expect "capax: task exit code=42" \
	        --expect "capax: task idle" \
	        --require-regex 'capax: task idle ticks=[0-9]+'

task-badptr-smoke: $(TASK_BADPTR_SMOKE_RUN_TARGETS)

$(TASK_BADPTR_SMOKE_BUILD_TARGETS): task-badptr-smoke-build-%: build-%
	@mkdir -p out/$*
	@set -eu; \
	    flags="--sysroot $(ROOT)/target/sysroot/$*-capax -C linker=$(RUST_LD) -C link-arg=-T$(ROOT)/targets/$*.ld"; \
	    CARGO_NET_OFFLINE=true RUSTC_BOOTSTRAP=1 \
	    CARGO_TARGET_$(call uc,$*)_CAPAX_RUSTFLAGS="$$flags" \
	    cargo build --release --quiet --features task-badptr-smoke \
	        --target targets/$*-capax.json -p capax-kernel \
	        --target-dir target/build/$*-task-badptr; \
	    cp target/build/$*-task-badptr/$*-capax/release/capax-kernel out/$*/capax-kernel-task-badptr-smoke

$(TASK_BADPTR_SMOKE_RUN_TARGETS): task-badptr-smoke-%: task-badptr-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-badptr-smoke \
	        --smoke --expect "capax: task starting" \
	        --expect "capax-user: about to bad pointer" \
	        --expect "capax: task exit code=7" \
	        --expect "capax: task idle" \
	        --require-regex 'capax: task idle ticks=[0-9]+'

$(TASK_FAULT_SMOKE_RUN_TARGETS): task-fault-smoke-%: task-fault-smoke-build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel-task-fault-smoke \
	        --smoke --expect "capax: task starting" \
	        --expect "capax-user: about to fault" \
	        --expect "capax: user write-protection fault" \
	        --expect "capax: task fault terminated" \
	        --expect "capax: task idle" \
	        --require-regex 'capax: task idle ticks=[0-9]+'

run: run-x86_64

$(RUN_TARGETS): run-%: build-%
	@$(PYTHON) tools/qemu.py --target $* --kernel out/$*/capax-kernel --interactive

test-host:
	@CARGO_NET_OFFLINE=true cargo test --quiet --target-dir target/host -p capax-abi -p capax-kernel-core

# A missing marker must make the QEMU harness fail; this exercises the timeout
# and failure path without touching the kernel images.
runner-self-test: build-x86_64
	@if $(PYTHON) tools/qemu.py --target x86_64 --kernel out/x86_64/capax-kernel \
	        --smoke --timeout 1 --expect "capax: deliberately-missing-marker" \
	        >/dev/null 2>&1; then \
	    echo "capax: runner self-test failed (missing marker was accepted)" >&2; \
	    exit 1; \
	fi
	@echo "capax: runner self-test ok (missing marker rejected on timeout)"

clippy:
	@CARGO_NET_OFFLINE=true cargo clippy --quiet --target-dir target/host \
	    -p capax-abi -p capax-kernel-core --all-targets -- -D warnings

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
	        $(PYTHON) tools/qemu.py --target $$target --kernel out/$$target/capax-kernel \
	            --smoke --metrics-file target/metrics/$$target-$$run.json > /dev/null || exit 1; \
	    done; \
	done
	@$(PYTHON) tools/metrics.py target/metrics/*.json

# Local plus CI gate. CI runs this on Linux with QEMU and rustc 1.80.0.
ci: check-toolchain fmt-check clippy test-host build smoke smoke-panic smp-smoke smp-sched-smoke smp-tlb-smoke smp-ipc-smoke smp-user-smoke smp-exec-smoke smp-irq-tlb-smoke smp-tlb-multi-smoke ap-smoke ap-init-smoke user-smoke user-fault-smoke sched-smoke task-smoke task-fault-smoke task-guard-smoke task-badptr-smoke task-multi-smoke task-timer-smoke task-tlb-smoke task-stress-smoke task-ipc-smoke init-smoke shell-smoke exec-smoke posix-hello-smoke posix-file-smoke posix-file-ext4-smoke posix-net-smoke posix-tcp-server-smoke posix-timer-smoke native-smoke perf-harness-smoke posix-stdin-smoke posix-dir-smoke posix-dir-ext4-smoke posix-shell-smoke init-smoke-x86_64 shell-smoke-x86_64 exec-smoke-x86_64 h3-smoke m4b-block-smoke m4b-fs-smoke m4b-fs-ext4-smoke m4c-net-smoke m4c-audio-smoke desktop-smoke desktop-mouse-smoke desktop-posix-smoke posix-fs-exec-smoke posix-apps-smoke desktop-apps-smoke h618-check h618-serial-check m4a-probe-smoke m4a-display-smoke m4a-input-smoke m4a-terminal-smoke m4a-probe-smoke-x86_64 m4a-display-smoke-x86_64 m4a-input-smoke-x86_64 m4a-terminal-smoke-x86_64 m4a-terminal-scrollback-smoke m4a-terminal-scrollback-smoke-x86_64 runner-self-test size-check

clean:
	rm -rf target out
