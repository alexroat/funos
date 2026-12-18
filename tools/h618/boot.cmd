# funos - Orange Pi Zero 3 / Allwinner H618, 64-bit.
# The FAT partition uses 8.3 names: FUNOS.BIN, FUNOS1G.DTB (or 2G/4G) and
# BOOT.SCR. U-Boot's distro bootcmd reads BOOT.SCR automatically; from a U-Boot
# console you can also run `source boot.cmd`.
# Select the DTB matching the board's RAM (1g default; 4g uses 3 GiB below the
# current arm64 physical limit).
setenv bootargs console=ttyS0,115200
fatload mmc 0:1 0x40200000 FUNOS.BIN
fatload mmc 0:1 0x4e000000 FUNOS1G.DTB
go 0x40200000
