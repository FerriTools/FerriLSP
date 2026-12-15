# TypeScript Language Server — Mechanics & Protocol Specification

Extracted directly from the TypeScript source files inside `/home/victor/Code/LSP/typescript-language-server-master.zip` (v6.1.0).
Note: The target archive contains plain TypeScript/JavaScript source code (no compiled native executable or machine-code function addresses). Every rule below is traced to its exact source file and line numbers.

## 1. CLI & Runtime Entry (`src/cli.ts:14-31`, `package.json:2-3`)
- Binary name: `typescript-language-server`
- Package version: `6.1.0` (`package.json:3`)
- Required flag for LSP mode: `--stdio` (`src/cli.ts:16`)
- Log level option: `--log-level <1..4>` (4 = Log, 3 = Info, 2 = Warn, 1 = Error; CLI default `2`, fallback `3` / `MessageType.Info`, `src/cli.ts:11,17-31`)

## 2. Supported Languages & File Schemes
- Language IDs (`src/configuration/languageIds.ts:13-19`): `typescript`, `typescriptreact`, `javascript`, `javascriptreact`, `jsx-tags`
- Semantic-supported URI schemes (`src/configuration/fileSchemes.ts:27-35`): `file`, `untitled`, `buffer`, `zipfile`
- Disabled URI schemes (`src/configuration/fileSchemes.ts:40`): `git`, `vsls`, `github`, `azurerepos`

## 3. LSP Server Capabilities (`src/lsp-server.ts:310-425`)
- `textDocumentSync`: `Incremental` (`2`)
- `completionProvider`: `triggerCharacters = [".", "\"", "'", "/", "@", "<"]`, `resolveProvider = true`
- `signatureHelpProvider`: `triggerCharacters = ["(", ",", "<"]`, `retriggerCharacters = [")"]`
- `hoverProvider`, `definitionProvider`, `typeDefinitionProvider`, `implementationProvider`, `referencesProvider`, `documentHighlightProvider`, `documentSymbolProvider`, `workspaceSymbolProvider`, `documentFormattingProvider`, `documentRangeFormattingProvider`, `foldingRangeProvider`, `selectionRangeProvider`, `inlayHintProvider`, `callHierarchyProvider`: `true`
- `linkedEditingRangeProvider`: `false`
- `renameProvider`: `{ "prepareProvider": true }`
- `codeLensProvider`: `{ "resolveProvider": true }`

## 4. Diagnostics Timing & Error Codes (`src/diagnosticsManager.ts:20`, `src/utils/errorCodes.ts:6-16`)
- `FileDiagnostics.firePublishDiagnostics` debounce interval: `50 ms` (`src/diagnosticsManager.ts:20`)
- `variableDeclaredButNeverUsed`: `[6196, 6133]` (`src/utils/errorCodes.ts:6`)
- `propertyDeclaretedButNeverUsed`: `[6138]` (`src/utils/errorCodes.ts:7`)
- `allImportsAreUnused`: `[6192]` (`src/utils/errorCodes.ts:8`)
- `unreachableCode`: `[7027]` (`src/utils/errorCodes.ts:9`) — implemented in `app/src/analyzer/parser.rs`
- `unusedLabel`: `[7028]` (`src/utils/errorCodes.ts:10`)
- `fallThroughCaseInSwitch`: `[7029]` (`src/utils/errorCodes.ts:11`)
- `notAllCodePathsReturnAValue`: `[7030]` (`src/utils/errorCodes.ts:12`)
- `incorrectlyImplementsInterface`: `[2420]` (`src/utils/errorCodes.ts:13`)
- `cannotFindName`: `[2552, 2304]` (`src/utils/errorCodes.ts:14`)
- `extendsShouldBeImplements`: `[2689]` (`src/utils/errorCodes.ts:15`)
- `asyncOnlyAllowedInAsyncFunctions`: `[1308]` (`src/utils/errorCodes.ts:16`) — implemented in `app/src/analyzer/parser.rs`

## 5. Signature Help Variadic Rule (`src/hover.ts:50-56`)
- `getActiveParameter`: when the active signature is variadic (`...param`), clamps `activeParameter` to `min(argumentIndex, parameters.length - 1)`. Implemented in `app/src/lsp/server.rs::handle_signature_help`.

## 6. Semantic Tokens Encoding (`src/lsp-server.ts:380-405`, `src/features/semantic-tokens.ts:4-45`)
- `TokenEncodingConsts.typeOffset`: `8` bits
- `TokenEncodingConsts.modifierMask`: `(1 << 8) - 1 = 255`
- `tokenTypes` (12): `class`, `enum`, `interface`, `namespace`, `typeParameter`, `type`, `parameter`, `variable`, `enumMember`, `property`, `function`, `member`
- `tokenModifiers` (6): `declaration`, `static`, `async`, `readonly`, `defaultLibrary`, `local`
- Delta encoding: 5 integers per token `[deltaLine, deltaStart, length, tokenType, tokenModifier]`

## 7. Custom Commands, Fix Names & Workspace Filters (`src/commands.ts:11-26`, `src/utils/fixNames.ts:7-25`, `src/lsp-server.ts:407-423`)
- Commands: `_typescript.applyRefactoring`, `_typescript.configurePlugin`, `_typescript.organizeImports`, `_typescript.applyRenameFile`, `_typescript.applyCompletionCodeAction`, `_typescript.goToSourceDefinition`
- Notification: `$/typescriptVersion`
- `willRename` file glob: `**/*.{ts,js,jsx,tsx,mjs,mts,cjs,cts}`
