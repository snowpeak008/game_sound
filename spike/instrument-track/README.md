# 纯乐器轨探针

这是一次最短验证，不是音乐引擎。`render_spike.py` 中的和弦、旋律、起止时间和力度全部写死；没有随机数、自动作曲、候选生成或 cherry-pick。脚本一次生成 `strong.mid` / `solo.mid`，并直接渲染对应 WAV。

## 试听文件

- `strong.wav`：强项段；Grand Piano（GM 0）+ Slow Strings（GM 49）+ 轻 Acoustic Bass（GM 32）。
- `solo.wav`：弱项段；暴露的 Solo Cello（GM 42）旋律 + 轻 Grand Piano（GM 0）伴奏。

两段使用同一个固定和声骨架 `Dm - Bb - F - C - A - Dm`，80 BPM、六个 4/4 小节（18 秒 MIDI）后保留约 2 秒采样衰减尾音。WAV 均为 20.000 秒、44.1 kHz、立体声、16-bit PCM，归一化到约 -1 dBFS。

在 Windows 资源管理器双击 WAV，或在 PowerShell 中运行：

```powershell
Invoke-Item .\strong.wav
Invoke-Item .\solo.wav
```

## 渲染栈

- Python：CPython 3.12.4，标准库 `venv`；没有修改或绕过仓库的 `uv.toml` 配置。
- MIDI：`mido==1.3.3`。
- 合成器：`tinysoundfont==0.3.7`（TinySoundFont Python bindings，自带 Windows wheel），MIT License。
  - PyPI：https://pypi.org/project/tinysoundfont/0.3.7/
  - 上游：https://github.com/nwhitehead/tinysoundfont-pybind
- SoundFont：GeneralUser GS v2.0.3，仓库提交 `684543d5e5efaef08d02be50dcda8d552478fa60`。
  - 作者页面：https://schristiancollins.com/generaluser.php
  - 本次固定来源：https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/684543d5e5efaef08d02be50dcda8d552478fa60/GeneralUser-GS.sf2
  - SF2 SHA-256：`9575028c7a1f589f5770fccc8cff2734566af40cd26ed836944e9a5152688cfe`

## SoundFont 许可证

GeneralUser GS 使用其自定义的 **GeneralUser GS License v2.0**。许可证明确允许不受限制地用于私人或商业音乐创作，也允许用其中样本制作可盈利的音乐录音。本目录保留了下载时的完整许可证原文 `GENERALUSER-LICENSE.txt`：

- 固定来源：https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/684543d5e5efaef08d02be50dcda8d552478fa60/documentation/LICENSE.txt
- 许可证文件 SHA-256：`7b32efefdf95ce38a043799f0659853ddc00fbaa14d8c50f0aca16b9b8b405be`

许可证同时披露：作者无法百分之百确认少数历史样本的最初来源。这里不省略或替作者扩大权利结论；商业使用前应阅读随附原文并按项目自身法务流程判断。

## 重建

在本目录的上两级项目根目录运行：

```powershell
& 'C:\Program Files\Python312\python.exe' -m venv --clear 'spike/instrument-track/.venv'
& 'spike/instrument-track/.venv/Scripts/python.exe' -m pip install -r 'spike/instrument-track/requirements.txt'
& 'spike/instrument-track/.venv/Scripts/python.exe' 'spike/instrument-track/render_spike.py'
```

当前输出：

- `strong.wav` SHA-256：`31e1a9e984ded6db0072d408046738db8c86bddf44824608df31dc3eeb0c3480`
- `solo.wav` SHA-256：`9c4e7f091eb381b4eec4e666bcac5f6838aff9e77aaec1b81a916591f5f88673`
