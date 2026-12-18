# ADR-0068: M4d.1 virtio-snd playback service

- Status: Accepted milestone (2026-12-18); audio service is a first slice
- Date: 2026-12-18
- Scope: common audio playback on QEMU arm64 virt
- Related: ADR-0063, ADR-0067

## Context

The user requires sound. The H618 physical audio codec is not available for
QEMU validation, and QEMU 9.2.1 has no H618 model. QEMU arm64 `virt` does expose
`virtio-sound-device` on the virtio-mmio bus, so the audio service path can be
validated on the agreed pre-hardware platform before any H618 codec work.

Linux/QEMU virtio-snd provides two streams by default: stream 0 playback and
stream 1 capture. The control queue uses a request/response descriptor pair;
PCM playback uses xfer/data/status descriptors.

## Decision

1. Init recognizes VirtIO device id 25 and spawns a separate `audio` service
   with its Device capability and a control endpoint. The kernel has no audio
   codec or mixer.
2. The service uses one 16-page DMA buffer for the control, event, TX and RX
   queue rings and their buffers. It sets up all four queues, reads the stream
   count from config (QEMU reports 2), and posts one event buffer.
3. Playback self-test:
   - control queue: `VIRTIO_SND_R_PCM_SET_PARAMS` on stream 0 with
     S16 / 48000 Hz / 2 channels, 16384-byte buffer and 4096-byte period;
   - `PREPARE`, `START`, sixteen 4096-byte PCM periods containing a 440 Hz
     square-wave tone, `STOP`, `RELEASE`;
   - TX queue chain: `virtio_snd_pcm_xfer` (device-read) + period data
     (device-read) + `virtio_snd_pcm_status` (device-write); completions use the
     existing device IRQ path.
   Every control response is checked for `VIRTIO_SND_S_OK` (0x8000).
4. QEMU runner gains `--audio` and `--audio-backend` (default `none`).
   `m4c-audio-smoke` uses the `wav` backend to capture the tone and verifies the
   PCM WAV from the host; `m4c-audio-demo` uses `AUDIO_BACKEND=coreaudio` by
   default for an audible 440 Hz tone while the serial console shows
   `funos-audio` markers.

## Evidence

- `make m4c-audio-smoke`: QEMU arm64 virt with a `wav` audio backend prints
  `funos-init: audio device found`, `streams 2`, `params ok`, `prepare ok`,
  `start ok`, `tone ok`, `stop ok`, `release ok`, `ready`; the host then reads
  the captured WAV and checks stereo/16-bit, 15,052 frames and sample range
  +/-8000. The captured tone is committed at
  [docs/audio/audio-tone.wav](../audio/audio-tone.wav).
- Final `make ci`: exit 0 in 57.1 s (incremental), 0 warnings, 105 host tests,
  142 smoke OK results including the new audio smoke.
- `make m4c-audio-demo` is the interactive audible variant using coreaudio by
  default. CI uses the `wav` backend, so no host audio device is required and
  the resulting signal is checked.

## Limits and next

- Playback self-test only: no audio API consumer, no capture/record, no mixer,
  volume, jack or device enumeration, no sample formats other than S16, no
  resampling, and no x86_64 audio smoke.
- QEMU virtio-snd is a virtual device; the H618 audio codec, I2S, DMA, clocks
  and amplifier are not implemented.
- Next: audio control API and playback of real samples, network API/DHCP and
  protocol stack, then H618 U-Boot/SPL/DTB and physical drivers.
