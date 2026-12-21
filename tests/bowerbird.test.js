const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const config = require('../omarchy/.config/omarchy/shell.json');

test('one Bowerbird widget, installed with the optional dashboard', () => {
  const entries = Object.values(config.bar.layout).flat();
  assert.equal(entries.filter(x => x.id === 'ruttydm.bowerbird').length, 1);
  const install = fs.readFileSync(__dirname + '/../install.sh', 'utf8');
  assert.match(install, /bwb-cloud\/apps\/dashboard\/install.sh/);
  assert.match(install, /"\$dashboard" --bar/);
  const bindings = fs.readFileSync(__dirname + '/../ginger/.config/hypr/ginger.lua', 'utf8');
  assert.match(bindings, /o.bind\("SUPER \+ B", "Bowerbird dashboard"/);
});
