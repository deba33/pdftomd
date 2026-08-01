# Graph Report - pdftomd  (2026-08-01)

## Corpus Check
- 47 files · ~45,650 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 592 nodes · 746 edges · 84 communities (27 shown, 57 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 10 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `0117ba37`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- PDF Validation and Ranges
- Desktop Capability Metadata
- Windows Capability Metadata
- Desktop Permission Types
- Windows Permission Types
- Graphify Build Workflows
- Rust Sidecar Bridge
- React Conversion Interface
- Frontend TypeScript Configuration
- Node Package Configuration
- Python PDF Converter
- Tauri Command Orchestration
- Tooling TypeScript Configuration
- Rust IPC Models
- Windows Runtime Bundling
- Graph Query Navigation
- Repository Graph Merging
- Webview Entry Shell
- Vite Branding Asset
- High Resolution App Icon
- Standard App Icon
- Small App Icon
- What You Must Do When Invoked
- ConverterTests
- graphify reference: extra exports and benchmark
- graphify reference: query, path, explain
- graphify reference: add a URL and watch a folder
- graphify reference: commit hook and native CLAUDE.md integration
- graphify reference: incremental update and cluster-only
- graphify reference: GitHub clone and cross-repo merge
- graphify reference: transcribe video and audio
- AGENTS.md
- extraction-spec.md
- Query-First Codebase Workflow
- Folder Watch and Auto Update
- URL Ingestion
- Neo4j and FalkorDB Exports
- Graph MCP Server
- SVG and GraphML Exports
- Token Reduction Benchmark
- Agent-Crawlable Wiki Export
- Extraction Confidence Model
- Deterministic Node IDs
- Knowledge Graph Hyperedges
- Semantic Similarity Edges
- GitHub Repository Clone
- Monorepo Subgraph Merge
- Claude Graphify Integration
- Post-Commit Graph Hook
- Breadth-First Graph Traversal
- Constrained Query Expansion
- Depth-First Graph Traversal
- Focused Node Explanation
- Query Feedback and Reflection Loop
- Shortest Concept Path
- Domain-Aware Whisper Prompt
- Whisper Media Transcription
- Incremental Graph Merge
- Cluster-Only Refresh
- Code-Only Incremental Update
- Incremental File Detection
- Community Labeling
- Existing Graph Fast Path
- Graph Build and Community Clustering
- Graph Health Check
- Graph Outputs
- Graphify Pipeline
- Manifest and Cost Tracking
- Semantic Extraction
- Structural AST Extraction
- Example PDF Document
- Python Converter Sidecar
- Embedded Python Runtime
- Bundled Java Runtime
- NSIS Installer
- OpenDataLoader PDF Package
- Tauri Windows Build
- Embedded WebView2 Bootstrapper
- Windows Installer Bundle

## God Nodes (most connected - your core abstractions)
1. `parse_page_range()` - 27 edges
2. `compilerOptions` - 19 edges
3. `compilerOptions` - 17 edges
4. `validate_pdf_header()` - 16 edges
5. `handle_exit()` - 15 edges
6. `What You Must Do When Invoked` - 12 edges
7. `start_conversion()` - 11 edges
8. `check_file_accessible()` - 11 edges
9. `definitions` - 10 edges
10. `definitions` - 10 edges

## Surprising Connections (you probably didn't know these)
- `select_pdf_file()` --calls--> `format_file_size()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `select_pdf_file()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `read_pdf_preview()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `read_markdown_output()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `start_conversion()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs

## Import Cycles
- None detected.

## Communities (84 total, 57 thin omitted)

### Community 0 - "PDF Validation and Ranges"
Cohesion: 0.08
Nodes (40): create_temp_file(), format_file_size(), parse_page_range(), Path, PathBuf, Result, String, Vec (+32 more)

### Community 1 - "Desktop Capability Metadata"
Cohesion: 0.05
Nodes (41): description, properties, required, type, Capability, Identifier, default, description (+33 more)

### Community 2 - "Windows Capability Metadata"
Cohesion: 0.05
Nodes (41): description, properties, required, type, Capability, Identifier, default, description (+33 more)

### Community 4 - "Desktop Permission Types"
Cohesion: 0.06
Nodes (31): anyOf, description, properties, required, type, definitions, CapabilityRemote, Number (+23 more)

### Community 5 - "Windows Permission Types"
Cohesion: 0.06
Nodes (31): anyOf, description, properties, required, type, definitions, CapabilityRemote, Number (+23 more)

### Community 7 - "Rust Sidecar Bridge"
Cohesion: 0.11
Nodes (35): Child, JoinHandle, build_converter_args(), capture_stderr(), finalize_conversion_result(), handle_exit(), image_format_to_str(), reading_order_to_str() (+27 more)

### Community 8 - "React Conversion Interface"
Cohesion: 0.11
Nodes (33): App(), WorkspaceState, ConsoleLog(), ConsoleLogProps, ConversionSettings(), ConversionSettingsProps, ConversionWorkspace(), ConversionWorkspaceProps (+25 more)

### Community 9 - "Frontend TypeScript Configuration"
Cohesion: 0.08
Nodes (24): compilerOptions, allowImportingTsExtensions, baseUrl, forceConsistentCasingInFileNames, isolatedModules, jsx, lib, module (+16 more)

### Community 10 - "Node Package Configuration"
Cohesion: 0.07
Nodes (28): dependencies, react, react-dom, react-markdown, remark-gfm, @tauri-apps/api, devDependencies, fast-check (+20 more)

### Community 11 - "Python PDF Converter"
Cohesion: 0.17
Nodes (19): Namespace, build_convert_kwargs(), classify_password_error(), convert_with_progress(), emit(), emit_complete(), emit_error(), emit_progress() (+11 more)

### Community 12 - "Tauri Command Orchestration"
Cohesion: 0.09
Nodes (34): FileInfo, Response, check_output_file_exists(), read_bytes_limited(), read_markdown_output(), read_output_asset(), read_pdf_preview(), resolve_jre_path() (+26 more)

### Community 13 - "Tooling TypeScript Configuration"
Cohesion: 0.11
Nodes (18): compilerOptions, allowImportingTsExtensions, composite, declaration, forceConsistentCasingInFileNames, isolatedModules, lib, module (+10 more)

### Community 14 - "Rust IPC Models"
Cohesion: 0.26
Nodes (12): ConversionParams, ConversionProgress, ConversionResult, FileInfo, ImageFormat, LogLevel, ReadingOrder, ImageFormat (+4 more)

### Community 15 - "Windows Runtime Bundling"
Cohesion: 0.07
Nodes (25): Application workflow, Architecture, Building the Windows installer, Columns are detected incorrectly, Development, Features, Knowledge graph for developers and AI agents, Overview (+17 more)

### Community 18 - "Webview Entry Shell"
Cohesion: 0.67
Nodes (3): PDF Converter HTML Shell, React Root Mount Point, Vite TypeScript Entry Point

### Community 19 - "Vite Branding Asset"
Cohesion: 0.67
Nodes (3): Amber to Orange Gradient, Cyan to Violet Gradient, Vite Logo Asset

### Community 28 - "What You Must Do When Invoked"
Cohesion: 0.08
Nodes (24): For /graphify add and --watch, For /graphify query, For the commit hook and native CLAUDE.md integration, For --update and --cluster-only, /graphify, Honesty Rules, Interpreter guard for subcommands, Part A - Structural extraction for code files (+16 more)

### Community 30 - "graphify reference: extra exports and benchmark"
Cohesion: 0.22
Nodes (8): graphify reference: extra exports and benchmark, Step 6b - Wiki (only if --wiki flag), Step 7 - Neo4j export (only if --neo4j or --neo4j-push flag), Step 7a - FalkorDB export (only if --falkordb or --falkordb-push flag), Step 7b - SVG export (only if --svg flag), Step 7c - GraphML export (only if --graphml flag), Step 7d - MCP server (only if --mcp flag), Step 8 - Token reduction benchmark (only if total_words > 5000)

### Community 31 - "graphify reference: query, path, explain"
Cohesion: 0.33
Nodes (5): For /graphify explain, For /graphify path, graphify reference: query, path, explain, Step 0 — Constrained query expansion (REQUIRED before traversal), Step 1 — Traversal

### Community 32 - "graphify reference: add a URL and watch a folder"
Cohesion: 0.50
Nodes (3): For /graphify add, For --watch, graphify reference: add a URL and watch a folder

### Community 33 - "graphify reference: commit hook and native CLAUDE.md integration"
Cohesion: 0.50
Nodes (3): For git commit hook, For native CLAUDE.md integration, graphify reference: commit hook and native CLAUDE.md integration

### Community 34 - "graphify reference: incremental update and cluster-only"
Cohesion: 0.50
Nodes (3): For --cluster-only, For --update (incremental re-extraction), graphify reference: incremental update and cluster-only

## Knowledge Gaps
- **263 isolated node(s):** `name`, `private`, `version`, `type`, `dev` (+258 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **57 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `definitions` connect `Desktop Permission Types` to `Desktop Capability Metadata`?**
  _High betweenness centrality (0.009) - this node is a cross-community bridge._
- **Why does `definitions` connect `Windows Permission Types` to `Windows Capability Metadata`?**
  _High betweenness centrality (0.009) - this node is a cross-community bridge._
- **Are the 4 inferred relationships involving `validate_pdf_header()` (e.g. with `read_markdown_output()` and `read_pdf_preview()`) actually correct?**
  _`validate_pdf_header()` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `name`, `private`, `version` to the rest of the system?**
  _284 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `PDF Validation and Ranges` be split into smaller, more focused modules?**
  _Cohesion score 0.08140610545790934 - nodes in this community are weakly interconnected._
- **Should `Desktop Capability Metadata` be split into smaller, more focused modules?**
  _Cohesion score 0.05121951219512195 - nodes in this community are weakly interconnected._
- **Should `Windows Capability Metadata` be split into smaller, more focused modules?**
  _Cohesion score 0.05121951219512195 - nodes in this community are weakly interconnected._