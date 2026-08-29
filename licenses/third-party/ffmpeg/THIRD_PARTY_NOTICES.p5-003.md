# FFmpeg Third-Party Notice Material

Status: P5-003 engineering release-review material. This is not MG-005 legal
approval and is not a final product-wide `THIRD_PARTY_NOTICES` file.

## Component

- Component: FFmpeg BtbN win64 LGPL shared build
- Version: `n8.1.2-22-g94138f6973-20260710`
- Variant: `win64-lgpl-shared`
- Locked archive: `offline-cache/toolchain/ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1.zip`
- Archive SHA-256: `CD39114D50AD2D17D892571D896F67FBE8B25333958682430F095EEFFBB58598`
- License text: `licenses/third-party/ffmpeg/LICENSE-LGPLv3.txt`

## Runtime Files

Release packaging may include only the required FFmpeg runtime files:

- `bin/ffmpeg.exe`
- `bin/ffprobe.exe`
- `bin/avcodec-62.dll`
- `bin/avdevice-62.dll`
- `bin/avfilter-11.dll`
- `bin/avformat-62.dll`
- `bin/avutil-60.dll`
- `bin/swresample-6.dll`
- `bin/swscale-9.dll`

`bin/ffplay.exe` is a tool binary in the upstream archive but is not required by
this product and must remain excluded from the release runtime profile unless a
later review explicitly approves it.

## Build Profile

The locked build must remain a shared LGPL profile:

- required flags include `--enable-shared` and `--disable-static`,
- GPL/nonfree flags are forbidden,
- GPL codec libraries such as `libx264` and `libx265` are disabled,
- `libfdk-aac` is disabled.

The P5-003 review records the exact `ffmpeg -version` and `ffprobe -version`
configuration text and hashes the actual local binaries.

## Replacement Boundary

FFmpeg shared DLLs and tool executables must be distributed separately from the
proprietary application code so users can replace the FFmpeg binaries with a
compatible build. The application must not statically link FFmpeg into the
proprietary binaries.

Final release packaging must include the applicable LGPL text, this notice
material or a later equivalent, and the source/replacement material recorded in
`SOURCE-OFFER.p5-003.md`.
