# funos - Orange Pi Zero 3 / Allwinner H618, 64-bit.
# Put funos.bin, funos-h618-1g.dtb (or 2g/4g) and boot.scr on the first FAT
# partition. U-Boot's distro bootcmd reads boot.scr automatically; from a U-Boot
# console you can also run `source boot.cmd`.
# Select the DTB matching the board's RAM (1g default; 4g uses 3 GiB below the
# current arm64 physical limit).
setenv bootargs console=ttyS0,115200
fatload mmc 0:1 0x40200000 funos.bin
fatload mmc 0:1 0x4e000000 funos-h618-1g.dtb
go 0x40200000
