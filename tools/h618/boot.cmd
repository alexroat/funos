# funos - Orange Pi Zero 3 / Allwinner H618, 64-bit.
# Put funos.bin and funos-h618-1g.dtb (or the U-Boot fdtfile) on the first FAT
# partition, then run this script from the U-Boot console (`source boot.cmd`).
# U-Boot's own $fdtfile is preferred so 1/2/4 GB RAM is described correctly.
setenv bootargs console=ttyS0,115200
fatload mmc 0:1 0x40200000 funos.bin
if test -n "${fdtfile}"; then
	fatload mmc 0:1 0x4e000000 ${fdtfile}
else
	fatload mmc 0:1 0x4e000000 funos-h618-1g.dtb
fi
go 0x40200000
