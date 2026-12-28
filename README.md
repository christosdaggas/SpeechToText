# Speech to Text

<img width="100%" alt="Speech to Text" src="docs/app.png" />

Turn your voice and audio recordings into text, right on your computer.

**Made for Fedora with the GNOME desktop (tested on Fedora 44).**

## What you can do

- Dictate using a keyboard shortcut and a small floating panel.
- Transcribe audio files, detect the language, or translate to English with Whisper.
- Search your transcription history and export your text.
- Optionally polish text with an AI service you choose.
- Choose your interface language and a light, dark or system theme.

Whisper is the default engine; Parakeet and Qwen3-ASR are optional local engines.
Download a model once, then transcribe offline. Vulkan GPU acceleration is included,
with CPU fallback.
For repeated dictation, Parakeet keeps its model in memory. Switching engines,
cancelling an active transcription or quitting releases it; Whisper also reuses its voice detector.

## Dictate without bringing the panel back

In **Settings → Dictation → Auto-paste**, enable **Type into the focused app** and
**Dictate without opening the mini panel**. Turn the latter off to restore the
recording and result windows. Optional sounds mark microphone start and stop.
Use **Try dictation in another app** to check your shortcut, permission and
paste chord in a real draft. **Copy last dictation** in the app menu recovers
the most recent result while the app is running. This option does not
change the main window workflow or the panel’s manual Paste button.

## Install

Download the Fedora x86_64 RPM from [GitHub Releases](https://github.com/christosdaggas/speech-to-text/releases/latest), then run:

```sh
sudo dnf install ./speech-to-text-1.0.2-*.x86_64.rpm
```

Open **Speech to Text** from GNOME's app launcher. Choose a model in
**Recognition → Model**, then record or open an audio file. Configure dictation
shortcuts and paste permissions in **Dictation & Audio → Dictation**.
The tray icon is optional; GNOME needs an AppIndicator extension to display it.

## Privacy

Audio is processed locally. Settings and history stay on your computer, and API
keys are stored in the system keyring. Optional cloud AI sends transcript text to
your chosen provider. The startup update check contacts GitHub and can be disabled
in Settings. See [PRIVACY.md](PRIVACY.md).

## Build and help

For a local Fedora RPM, run `bash scripts/build-rpm.sh`; the result is always saved
in `dist/rpm/`. Build requirements and developer checks are in
[CONTRIBUTING.md](CONTRIBUTING.md).

[What's new](CHANGELOG.md) · [Security](SECURITY.md) ·
[Website](https://chrisdaggas.com) · [Contact](mailto:info@chrisdaggas.com)

See [LICENSE](LICENSE) and [third-party notices](native/NOTICE).
