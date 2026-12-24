// Usage: node noodle_hook.js start|stop
// Tells Noodle that Claude started or finished working. Never prints, never fails, always ends within half a second.
const { readFileSync } = require('fs');
const { request } = require('http');
const { join } = require('path');

const quit = () => process.exit(0);
process.on('uncaughtException', quit);
setTimeout(quit, 450);

// The port can be changed in Noodle's settings.
function port() {
  try {
    return JSON.parse(readFileSync(join(process.env.APPDATA, 'noodle', 'settings.json'), 'utf8')).api.port || 47321;
  } catch {
    return 47321;
  }
}

const path = process.argv[2] === 'stop' ? '/stop' : '/start';
request({ host: '127.0.0.1', port: port(), path, method: 'POST' }, answer => answer.resume().on('end', quit)).on('error', quit).end();
