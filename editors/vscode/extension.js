
const vscode = require("vscode");
const fs = require("fs");
const path = require("path");
const { execFile } = require("child_process");

let diagnosticCollection;
let outputChannel;
let runOutputChannel;

const diagnosticTimers = new Map();

const DIAGNOSTIC_DELAY = 600;

function findCargoProject(startPath) {
    if (!startPath) {
        return null;
    }

    let current = startPath;

    while (true) {
        const manifest = path.join(current, "Cargo.toml");
        const mainFile = path.join(current, "src", "main.rs");

        if (
            fs.existsSync(manifest) &&
            fs.existsSync(mainFile)
        ) {
            return current;
        }

        const parent = path.dirname(current);

        if (parent === current) {
            return null;
        }

        current = parent;
    }
}

function locateProject(document, extensionPath) {
    const candidates = [];

    if (document && document.uri.scheme === "file") {
        candidates.push(path.dirname(document.uri.fsPath));
    }

    for (const folder of vscode.workspace.workspaceFolders || []) {
        candidates.push(folder.uri.fsPath);
    }

    candidates.push(extensionPath);

    for (const candidate of candidates) {
        const root = findCargoProject(candidate);

        if (root) {
            return root;
        }
    }

    return null;
}

function convertDiagnostics(document, records) {
    return records.map(record => {
        let range;

        if (record.location) {
            const line = Math.max(
                0,
                Math.min(
                    record.location.line - 1,
                    document.lineCount - 1
                )
            );

            const column = Math.max(
                0,
                record.location.column - 1
            );

            const lineText = document.lineAt(line);

            const start = Math.min(
                column,
                lineText.text.length
            );

            const end = Math.min(
                start + 1,
                lineText.text.length
            );

            range = new vscode.Range(
                line,
                start,
                line,
                end
            );
        } else {
            range = new vscode.Range(0, 0, 0, 1);
        }

        let message = record.message || "Unknown SEMA error.";

        if (record.suggestion) {
            message += "\n\nHelp: " + record.suggestion;
        }

        const diagnostic = new vscode.Diagnostic(
            range,
            message,
            record.severity === "warning"
                ? vscode.DiagnosticSeverity.Warning
                : vscode.DiagnosticSeverity.Error
        );

        diagnostic.code = record.code;
        diagnostic.source = "SEMA · " + record.category;

        return diagnostic;
    });
}

function runDiagnostics(document, extensionPath) {
    if (
        document.uri.scheme !== "file" ||
        document.languageId !== "sema"
    ) {
        return;
    }

    const projectRoot = locateProject(
        document,
        extensionPath
    );

    if (!projectRoot) {
        diagnosticCollection.set(document.uri, []);

        outputChannel.appendLine(
            "Could not locate the Rcompiler project for " +
            document.fileName
        );

        return;
    }

    const manifestPath = path.join(
        projectRoot,
        "Cargo.toml"
    );

    const filePath = document.uri.fsPath;
    const documentVersion = document.version;

    execFile(
        "cargo",
        [
            "run",
            "--quiet",
            "--manifest-path",
            manifestPath,
            "--bin",
            "sema-diagnostics",
            "--",
            filePath
        ],
        {
            cwd: projectRoot,
            windowsHide: true,
            encoding: "utf8",
            maxBuffer: 1024 * 1024
        },
        (error, stdout, stderr) => {
            const currentDocument =
                vscode.workspace.textDocuments.find(
                    item =>
                        item.uri.toString() ===
                        document.uri.toString()
                );

            if (
                !currentDocument ||
                currentDocument.version !== documentVersion
            ) {
                return;
            }

            let response;

            try {
                response = JSON.parse(stdout.trim());
            } catch {
                diagnosticCollection.set(document.uri, []);

                outputChannel.appendLine(
                    "SEMA diagnostics could not be read."
                );

                if (stderr) {
                    outputChannel.appendLine(stderr);
                }

                if (error) {
                    outputChannel.appendLine(error.message);
                }

                return;
            }

            const diagnostics = convertDiagnostics(
                document,
                response.diagnostics || []
            );

            diagnosticCollection.set(
                document.uri,
                diagnostics
            );
        }
    );
}

function scheduleDiagnostics(document, extensionPath) {
    if (
        document.languageId !== "sema" ||
        document.uri.scheme !== "file"
    ) {
        return;
    }

    const key = document.uri.toString();

    const existingTimer = diagnosticTimers.get(key);

    if (existingTimer) {
        clearTimeout(existingTimer);
    }

    const timer = setTimeout(() => {
        diagnosticTimers.delete(key);

        runDiagnostics(document, extensionPath);
    }, DIAGNOSTIC_DELAY);

    diagnosticTimers.set(key, timer);
}

async function runCommand(command, extensionPath) {
    const editor = vscode.window.activeTextEditor;

    if (!editor) {
        vscode.window.showWarningMessage(
            "SEMA: Open a .sm file first."
        );
        return;
    }

    const document = editor.document;

    if (
        document.uri.scheme !== "file" ||
        !document.fileName.endsWith(".sm")
    ) {
        vscode.window.showWarningMessage(
            "SEMA: This command requires a saved .sm file."
        );
        return;
    }

    if (document.isDirty) {
        const saved = await document.save();

        if (!saved) {
            vscode.window.showWarningMessage(
                "SEMA: Save the file before continuing."
            );
            return;
        }
    }

    const projectRoot = locateProject(
        document,
        extensionPath
    );

    if (!projectRoot) {
        vscode.window.showErrorMessage(
            "SEMA: Could not find the Rcompiler project. " +
            "Open your SEMA project in VS Code."
        );
        return;
    }

    const manifestPath = path.join(
        projectRoot,
        "Cargo.toml"
    );

    const filePath = document.uri.fsPath;
    const fileName = path.basename(filePath);

    runOutputChannel.clear();

    runOutputChannel.appendLine(
        `SEMA · ${command === "run" ? "Running" : "Checking"} ${fileName}`
    );

    runOutputChannel.appendLine("");

    runOutputChannel.show(true);

    execFile(
        "cargo",
        [
            "run",
            "--quiet",
            "--manifest-path",
            manifestPath,
            "--bin",
            "sema",
            "--",
            command,
            filePath
        ],
        {
            cwd: projectRoot,
            windowsHide: true,
            encoding: "utf8",
            maxBuffer: 1024 * 1024
        },
        (error, stdout, stderr) => {
            const cleanOutput = stdout.replace(
                /^(Running|Checking) .*\r?\n/,
                ""
            );

            if (cleanOutput.trim()) {
                runOutputChannel.append(cleanOutput);
            }

            if (stderr.trim()) {
                runOutputChannel.appendLine(stderr);
            }

            if (
                error &&
                !stdout.trim() &&
                !stderr.trim()
            ) {
                runOutputChannel.appendLine(error.message);
            }

            if (
                !cleanOutput.trim() &&
                !stderr.trim() &&
                !error
            ) {
                runOutputChannel.appendLine(
                    "SEMA completed successfully."
                );
            }
        }
    );
}

function activate(context) {
    diagnosticCollection =
        vscode.languages.createDiagnosticCollection("sema");

    outputChannel =
        vscode.window.createOutputChannel("SEMA Diagnostics");

    runOutputChannel =
        vscode.window.createOutputChannel("SEMA");

    const extensionPath = context.extensionPath;

    const runDisposable = vscode.commands.registerCommand(
        "sema.runCurrentFile",
        () => runCommand("run", extensionPath)
    );

    const checkDisposable = vscode.commands.registerCommand(
        "sema.checkCurrentFile",
        () => runCommand("check", extensionPath)
    );

    const openDisposable =
        vscode.workspace.onDidOpenTextDocument(document => {
            scheduleDiagnostics(document, extensionPath);
        });

    const changeDisposable =
        vscode.workspace.onDidChangeTextDocument(event => {
            scheduleDiagnostics(
                event.document,
                extensionPath
            );
        });

    const saveDisposable =
        vscode.workspace.onDidSaveTextDocument(document => {
            scheduleDiagnostics(document, extensionPath);
        });

    const closeDisposable =
        vscode.workspace.onDidCloseTextDocument(document => {
            const key = document.uri.toString();
            const timer = diagnosticTimers.get(key);

            if (timer) {
                clearTimeout(timer);
                diagnosticTimers.delete(key);
            }

            diagnosticCollection.delete(document.uri);
        });

    context.subscriptions.push(
        runDisposable,
        checkDisposable,
        openDisposable,
        changeDisposable,
        saveDisposable,
        closeDisposable,
        diagnosticCollection,
        outputChannel,
        runOutputChannel
    );

    for (const document of vscode.workspace.textDocuments) {
        scheduleDiagnostics(document, extensionPath);
    }

    console.log("SEMA language extension activated.");
}

function deactivate() {
    for (const timer of diagnosticTimers.values()) {
        clearTimeout(timer);
    }

    diagnosticTimers.clear();
}

module.exports = {
    activate,
    deactivate
};
