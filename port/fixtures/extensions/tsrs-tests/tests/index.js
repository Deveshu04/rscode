const assert = require('node:assert/strict');
const vscode = require('vscode');
const { execFileSync } = require('node:child_process');
const { realpathSync } = require('node:fs');

// MDX comes first: opening an .mdx file alone starts tsrs, and the tsserver handoff at the end stops it.
async function checkMdx() {
	const uri = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'mdx-smoke.mdx');
	const document = await vscode.workspace.openTextDocument(uri);
	const editor = await vscode.window.showTextDocument(document);
	assert.equal(document.languageId, 'mdx');
	const word = new vscode.Position(4, 2);
	const read = async () => {
		const hovers = await vscode.commands.executeCommand('vscode.executeHoverProvider', uri, word);
		const symbols = await vscode.commands.executeCommand('vscode.executeDocumentSymbolProvider', uri);
		return { hover: hovers.flatMap(hover => hover.contents).map(content => content.value ?? content).join('\n'), symbols: (symbols ?? []).map(symbol => symbol.name) };
	};
	let state = await read();
	for (let attempt = 0; attempt < 120 && !(state.hover.includes('"hello"') && state.symbols.includes('Heading')); attempt++) {
		await new Promise(resolve => setTimeout(resolve, 250));
		state = await read();
	}
	assert(state.hover.includes('"hello"'), 'missing type in MDX: ' + state.hover);
	assert(state.symbols.includes('Heading'), 'missing MDX heading: ' + state.symbols);
	const definitions = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', uri, word);
	assert(definitions.some(item => (item.uri ?? item.targetUri).path.endsWith('/mdx-lib.js')), 'missing MDX definition');
	editor.selection = new vscode.Selection(2, 2, 2, 9);
	await vscode.commands.executeCommand('mdx.toggleStrong');
	assert.equal(document.lineAt(2).text, '# **Heading**');
	await vscode.commands.executeCommand('workbench.action.files.revert');
	console.log('ok mdx types, definition, symbols and toggle command');
}

exports.run = async () => {
	await checkMdx();
	const uri = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'tsrs-smoke.ts');
	const document = await vscode.workspace.openTextDocument(uri);
	await vscode.window.showTextDocument(document);
	const expected = realpathSync(vscode.extensions.getExtension('vscode.typescript-language-features').extensionPath + '/tsrs/tsrs');
	const children = () => execFileSync('ps', ['-axo', 'ppid=,command='], { encoding: 'utf8' }).split('\n')
		.map(line => line.trim()).filter(line => line.startsWith(process.pid + ' ')).map(line => line.slice(String(process.pid).length).trim());
	for (let attempt = 0; attempt < 120; attempt++) {
		const diagnostics = vscode.languages.getDiagnostics(uri);
		if (diagnostics.some(d => Number(d.code?.value ?? d.code) === 2322)) break;
		await new Promise(resolve => setTimeout(resolve, 250));
	}
	const servers = children();
	assert.equal(servers.filter(command => command.startsWith(expected + ' --lsp')).length, 1, JSON.stringify(servers));
	assert(!servers.some(command => command.includes('tsserver.js')));
	assert(vscode.languages.getDiagnostics(uri).some(d => Number(d.code?.value ?? d.code) === 2322), 'missing TS2322');
	const results = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', uri, new vscode.Position(1, 6));
	assert(results.items.some(item => (item.label.label ?? item.label) === 'toUpperCase'), 'missing string completion');
	const definitions = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', uri, new vscode.Position(1, 2));
	assert(definitions.some(item => (item.range ?? item.targetSelectionRange).start.line === 0), 'missing definition');
	// The old protocol is still available to extensions. Requesting it releases the LSP server.
	const info = await vscode.commands.executeCommand('typescript.tsserverRequest', 'quickinfo', { file: uri, line: 2, offset: 2 });
	assert(info?.body?.displayString?.includes('word'), JSON.stringify(info));
	for (let attempt = 0; attempt < 40 && children().some(command => command.startsWith(expected + ' ')); attempt++) {
		await new Promise(resolve => setTimeout(resolve, 100));
	}
	assert(!children().some(command => command.startsWith(expected + ' ')), 'tsrs still running after tsserver took over');
	console.log('ok tsrs diagnostics, completion, definition and tsserver handoff');
};
