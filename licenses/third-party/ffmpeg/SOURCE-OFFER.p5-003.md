# FFmpeg Source And Replacement Material

Status: P5-003 engineering release-review material. This records the intended
source/replacement obligations for the locked FFmpeg build and must be reviewed
again before MG-005 legal approval.

## Locked Build

- Component: FFmpeg BtbN win64 LGPL shared build
- Version: `n8.1.2-22-g94138f6973-20260710`
- Upstream release record: `toolchain-lock.json` entry `ffmpeg`
- Locked archive path: `offline-cache/toolchain/ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1.zip`
- Archive SHA-256: `CD39114D50AD2D17D892571D896F67FBE8B25333958682430F095EEFFBB58598`
- Local install root: `.toolchain/ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1/`

## Source And Build Information

The release record must retain enough information to identify the exact FFmpeg
source, build profile and distributed binary set:

- FFmpeg version line from `ffmpeg -version`,
- complete configuration line from `ffmpeg -version`,
- complete configuration line from `ffprobe -version`,
- SHA-256 hashes for `ffmpeg.exe`, `ffprobe.exe` and all distributed DLLs,
- the LGPL license text at `licenses/third-party/ffmpeg/LICENSE-LGPLv3.txt`.

## Replacement Instructions

The product must load FFmpeg from replaceable files, not from statically linked
proprietary application code. A user replacement build must provide compatible
`ffmpeg.exe`, `ffprobe.exe` and DLL names under the same runtime directory, and
the replacement must satisfy the same audio contract expected by the application.

## Release Packaging Requirement

Before public release, the final release artifact must prove that:

- the packaged FFmpeg files match the P5-003 SBOM hashes, or the SBOM is updated,
- `ffplay.exe` is excluded unless separately approved,
- the LGPL license text and notices are included,
- this source/replacement material or a later legal-approved equivalent is included,
- MG-005 records legal/commercial approval for the final packaged artifact.
