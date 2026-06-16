# IFC Analyzer

![alt text](assets/icons/iconifc.ico)

A desktop application for scanning IFC files in a folder and extracting key BIM metadata.

Built with Rust and egui/eframe, IFC Analyzer gives a fast overview of IFC versions, authoring applications, georeferencing presence, and export details across many files.

--> If you are using Windows and do not want to build from source, you can download the prebuilt `.exe` from the repository Releases page.

![interface](assets/imgs/Interface.jpg)

## Features

- Recursively scans a selected folder for `.ifc` files.
- Extracts IFC metadata per file:
  - IFC schema/version (`FILE_SCHEMA`)
  - View definition / MVD (`FILE_DESCRIPTION`)
  - Originating system (`FILE_NAME`)
  - Application full name, developer, version, identifier (`IFCAPPLICATION` + `IFCORGANIZATION`)
  - Georeference presence (`IFCMAPCONVERSION` or `IFCPROJECTEDCRS`)
- Interactive table with:
  - Column sorting
  - Text filtering
  - File details side panel
- Dashboard summary with:
  - Total files
  - Georeferenced vs non-georeferenced count
  - Parse error count
  - Version distribution
  - Top application distribution
- CSV export of the currently visible (filtered/sorted) rows.
- Windows executable icon and app window/taskbar icon configured from `assets/icons/iconifc.ico`.

## How It Works

1. Select a folder in the UI.
2. IFC files are scanned recursively in a background thread.
3. Metadata is parsed from STEP header/data sections using targeted regex and lightweight STEP argument parsing.
4. Results are shown in a sortable/filterable table and summarized in a dashboard.
5. Optionally export current results to CSV.

## Requirements

- Rust toolchain (stable) via [rustup](https://rustup.rs/)
- Windows, macOS, or Linux for native GUI execution

## Run Locally

```bash
cargo run
```

For optimized performance:

```bash
cargo run --release
```

## Build Release Binary

```bash
cargo build --release
```

Release binary location:

- Windows: `target/release/ifc_analyzer.exe`
- Linux/macOS: `target/release/ifc_analyzer`

## Project Structure

```text
src/
  main.rs        App startup, native options, icon loading
  app.rs         UI, dashboard, table, filtering/sorting, CSV export
  ifc_parser.rs  IFC file scanning and metadata parsing
  models.rs      Data models and aggregate statistics
assets/
  icons/
    iconifc.ico  Application icon (exe + runtime window/taskbar)
build.rs         Windows resource icon embedding
```

## Notes

- Parsing is designed to be robust for common IFC exports while remaining fast.
- If a file cannot be read/parsing fails, it is still listed with an error marker.
- Georeference detection is presence-based (entity existence), not a full coordinate-system validation.

## Roadmap Ideas

- Drag-and-drop folder support
- Multi-folder scan sessions
- More georeferencing diagnostics
- Additional export formats (JSON/XLSX)
- Automated tests with sample IFC fixtures

## License

Add your preferred license (for example MIT, Apache-2.0, or proprietary).

## Contributing

Issues and pull requests are welcome.

If you contribute parser improvements, include sample IFC cases that demonstrate the change.
