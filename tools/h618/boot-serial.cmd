# funos - Orange Pi Zero 3 / H618, serial initrd variant.
# FAT files: FUNOS.BIN (init-smoke kernel), FUNOS1G.DTB, INITRD.BIN, BOOT.SCR.
# The DTB chosen bootargs select the 256 KiB initrd at 0x4f000000. Without a
# display the init service falls back to the serial console/shell.
setenv bootargs console=ttyS0,115200
fatload mmc 0:1 0x40200000 FUNOS.BIN
fatload mmc 0:1 0x4e000000 FUNOS1G.DTB
fatload mmc 0:1 0x4f000000 INITRD.BIN
go 0x40200000
