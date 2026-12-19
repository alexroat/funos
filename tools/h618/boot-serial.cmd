# capax - Orange Pi Zero 3 / H618, serial initrd variant.
# FAT files: CAPAX.BIN (init-smoke kernel), CAPAX1G.DTB, INITRD.BIN, BOOT.SCR.
# The DTB chosen bootargs select the 512 KiB initrd at 0x4f000000. Without a
# display the init service falls back to the serial console/shell.
setenv bootargs console=ttyS0,115200
fatload mmc 0:1 0x40200000 CAPAX.BIN
fatload mmc 0:1 0x4e000000 CAPAX1G.DTB
fatload mmc 0:1 0x4f000000 INITRD.BIN
go 0x40200000
