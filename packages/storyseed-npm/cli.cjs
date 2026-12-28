#!/usr/bin/env node
const { spawn } = require('node:child_process');
const path = require('node:path');

const binary = {
  'win32-x64': 'windows-x64.exe',
  'linux-x64': 'linux-x64',
  'darwin-arm64': 'macos-arm64',
}[`${process.platform}-${process.arch}`];
if (!binary) {
  console.error('StorySeed requires Windows x64, Linux x64 (glibc 2.39+) or macOS arm64.');
  process.exit(1);
}
const env = { ...process.env };
if (!env.STORYSEED_FFMPEG) {
  const ffmpeg = require('@seankit/ffmpeg').path;
  if (ffmpeg) env.STORYSEED_FFMPEG = ffmpeg;
}
const server = spawn(path.join(__dirname, 'bin', binary), process.argv.slice(2), {
  env,
  stdio: 'inherit',
});
server.on('error', (error) => {
  console.error(error.message);
  process.exitCode = 1;
});
for (const signal of ['SIGTERM', 'SIGINT']) {
  process.on(signal, () => server.kill(signal));
}
server.on('exit', (code) => { process.exitCode = code ?? 1; });
