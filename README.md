# SpeakCrisp

![SpeakCrisp](assets/speakcrisp-banner.webp)

SpeakCrisp converts speech to text on your computer. Use a shortcut to dictate into the app you are already using or transcribe audio files from History.

## Install on Windows

Download the x64 installer from [SpeakCrisp Releases](https://github.com/Aztech-1729/SpeakCrisp/releases/latest). Open SpeakCrisp, choose a model, and follow the microphone and shortcut setup. Select **Update available** in the footer to install a signed update. Portable installations use the release installer.

## Use SpeakCrisp

- Change your microphone, shortcut, and preferred languages in **General**.
- Choose a recognition model in **Models**. Parakeet TDT v2 recognizes English. Choose a multilingual model for other languages.
- Compare measured grades, decoding speed, and live accuracy in **Models → Benchmarks**. See the [benchmark methods](BENCHMARKS.md).
- Open **History** to review dictation or transcribe a file.
- Open **About** to find the application data and log directories.

Speech recognition runs locally by default. In **Models → More offline models**, you can download Indic-Transcribe models for Hindi, Indian English, and other Indic languages. [Model terms and attribution](https://huggingface.co/bodhan-ai/indic-transcribe-flex#license--terms-of-use)

Go to **Models → Dictation service** to use a cloud provider or a local transcription server. Cloud dictation sends the completed microphone recording to your selected provider and requires a provider API key. **Local server** connects to an OpenAI-compatible transcription endpoint on this computer. File transcription in History uses your on-device model. Optional post-processing uses the provider you configure.

Use **Models → English and Hindi models** to pair two downloaded models for offline dictation. In Auto mode, the English model checks Hindi results and restores matching English phrases. **General → Automatic translation** lets you keep the spoken language or translate to English or Hindi using your post-processing provider.

Turn on **General → Hinglish (Roman Hindi)** to write dictated Hindi in Latin letters. This changes the writing style of the transcript and works offline.

## Development

See [BUILD.md](BUILD.md) for setup and [CONTRIBUTING.md](CONTRIBUTING.md) for tests and contributions. Report bugs in [SpeakCrisp Issues](https://github.com/Aztech-1729/SpeakCrisp/issues).

## License

SpeakCrisp builds on [Handy](https://github.com/cjpais/Handy) by CJ Pais and contributors. See [LICENSE](LICENSE) for the MIT license and copyright notice.
