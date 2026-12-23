// Claude configurations made by Order Studio 2 start this file with Node (or with OrderStudio.exe).
// The server is now inside OrderStudio.exe: hand over to it.
const { spawn } = require('node:child_process');
const path = require('node:path');

const exe = path.join(__dirname, '..', '..', 'OrderStudio.exe');
const server = spawn(exe, ['mcp'], { stdio: 'inherit', windowsHide: true });
server.on('error', (e) => { console.error(e.message); process.exit(1); });
server.on('exit', (code) => process.exit(code ?? 0));
