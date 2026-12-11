'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {spawnSync} = require('node:child_process');
const root = path.resolve(__dirname, '..');
const source = path.join(root, 'build/npm');
const pkg = require(path.join(source, 'package.json'));
const installer = require(path.join(source, 'install.js'));

function run(program, args, options = {}) {
  const result = spawnSync(program, args, {encoding: 'utf8', ...options});
  if (result.error) throw result.error;
  assert.equal(result.status, 0, `${program}: ${result.stderr}`);
  return result.stdout;
}

async function main() {
  assert.ok(process.env.npm_execpath, 'Run this with npm --prefix build/npm run test:package');
  const asset = installer.assetName();
  const releaseAsset = path.join(root, 'dist/artifacts', asset);
  const binary = process.env.MONGODB_CLI_TEST_BINARY || (fs.existsSync(releaseAsset) ? releaseAsset : path.join(root, 'target/release', process.platform === 'win32' ? 'mongodb-cli.exe' : 'mongodb-cli'));
  assert.equal(run(binary, ['--version']).trim(), pkg.version);
  const temporary = fs.mkdtempSync(path.join(os.tmpdir(), 'mongodb-npm-pack-'));
  try {
    const env = {...process.env, npm_config_cache: path.join(temporary, 'cache')};
    const cliEnv = {...process.env, MONGODB_CLI_CONFIG: path.join(temporary, 'empty.toml')};
    delete cliEnv.MONGODB_URI;
    delete cliEnv.MONGODB_CLI_ACCESS;
    const npm = args => run(process.execPath, [process.env.npm_execpath, ...args], {cwd: source, env});
    const output = npm(['pack', '--ignore-scripts', '--json', '--pack-destination', temporary]);
    // npm 11 returns an array and npm 12 returns an object keyed by package name.
    const packages = Object.values(JSON.parse(output));
    assert.equal(packages.length, 1, 'Expected npm pack to produce one package');
    const [packed] = packages;
    assert.equal(packed.name, '@cognelis/mongodb-cli');
    assert.equal(packed.version, pkg.version);
    const allow = new Set(['package.json', 'README.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'install.js', 'check-release.js', 'bin/mongodb-cli.js']);
    assert.deepEqual(new Set(packed.files.map(file => file.path)), allow);
    const project = path.join(temporary, 'project');
    npm(['install', '--prefix', project, '--ignore-scripts', '--no-audit', '--no-fund', '--package-lock=false', path.join(temporary, packed.filename)]);
    const installed = path.join(project, 'node_modules/@cognelis/mongodb-cli');
    assert.equal(JSON.parse(fs.readFileSync(path.join(installed, 'package.json'))).license, 'MIT');
    assert.deepEqual(fs.readFileSync(path.join(installed, 'LICENSE')), fs.readFileSync(path.join(root, 'LICENSE')));
    assert.deepEqual(
      fs.readFileSync(path.join(installed, 'THIRD_PARTY_NOTICES.md')),
      fs.readFileSync(path.join(root, 'plugins/mongodb-cli/skills/mongodb-cli/THIRD_PARTY_NOTICES.md')),
    );
    const launcher = path.join(installed, 'bin/mongodb-cli.js');
    assert.ok(fs.existsSync(path.join(project, 'node_modules/.bin', process.platform === 'win32' ? 'mongodb-cli.cmd' : 'mongodb-cli')));
    const data = fs.readFileSync(binary);
    // The pre-release network fixture supplies the freshly built native binary.
    // Post-release verification repeats installation against the public URLs.
    await require(path.join(installed, 'install.js')).install({
      repository: 'https://github.com/example/mongodb-cli',
      fetcher: async url => url.endsWith('/checksums.txt') ? Buffer.from(`${installer.sha256(data)} ${asset}\n`) : data,
    });
    const value = JSON.parse(run(process.execPath, [launcher, 'version', '--output', 'json'], {env: cliEnv}));
    assert.equal(value.data.version, pkg.version);
    assert.equal(value.schemaVersion, '1');
    cliEnv.CLAUDE_CONFIG_DIR = path.join(temporary, 'claude');
    assert.equal(run(process.execPath, [launcher, 'skill', 'show'], {env: cliEnv}),
      fs.readFileSync(path.join(root, 'plugins/mongodb-cli/skills/mongodb-cli/SKILL.md'), 'utf8'));
    const skills = JSON.parse(run(process.execPath, [launcher, 'skills', 'status', '--target', 'claude', '--output', 'json'], {env: cliEnv}));
    assert.equal(skills.command, 'skills.status');
    assert.ok(skills.data.length > 0);
    assert.ok(skills.data.every(item => item.agent === 'claude' && item.status === 'missing' && item.bundledVersion === pkg.version));
    assert.ok(!fs.existsSync(cliEnv.CLAUDE_CONFIG_DIR), 'status must not create an installation');
    run(process.execPath, [launcher, 'skills', 'install', '--target', 'claude', '--output', 'json'], {env: cliEnv});
    assert.deepEqual(
      fs.readFileSync(path.join(cliEnv.CLAUDE_CONFIG_DIR, 'skills/mongodb-cli/THIRD_PARTY_NOTICES.md')),
      fs.readFileSync(path.join(installed, 'THIRD_PARTY_NOTICES.md')),
    );
    const plan = JSON.parse(run(process.execPath, [launcher, '--output', 'json', '--dry-run', 'documents', 'delete', 'app', 'items', '--filter', '{}'], {env: cliEnv}));
    assert.equal(plan.command, 'documents.plan');
    assert.equal(plan.data.executed, false);
    assert.equal(plan.data.authorizationChecked, false);
    assert.equal(plan.data.emptyFilter, true);
    const updateFile = path.join(temporary, 'update.json');
    fs.writeFileSync(updateFile, '{"$set":{"reviewed":true}}');
    const filterFile = path.join(temporary, 'filter.json');
    fs.writeFileSync(filterFile, '{"status":"failed"}');
    const updatePlan = JSON.parse(run(process.execPath, [launcher, '--output', 'json', '--dry-run', 'documents', 'update', 'app', 'items', '--filter-file', filterFile, '--update-file', updateFile], {env: cliEnv}));
    assert.equal(updatePlan.data.request.update.$set.reviewed, true);
    assert.equal(updatePlan.data.executed, false);
    assert.equal(updatePlan.data.request.filter.status, 'failed');
    const aggregatePlan = JSON.parse(run(process.execPath, [launcher, '--output', 'json', '--dry-run', '--yes', 'documents', 'aggregate', 'app', 'items', '--pipeline', '[{"$out":"archive"}]'], {env: cliEnv}));
    assert.equal(aggregatePlan.data.executed, false);
    assert.equal(aggregatePlan.data.pagingMode, 'unpaged_write');
    assert.deepEqual(aggregatePlan.data.writeTargets, ['$out replaces every document in app.archive']);
    const invalidFilter = path.join(temporary, 'invalid-filter.json');
    fs.writeFileSync(invalidFilter, '[]');
    const rejectedFilter = spawnSync(process.execPath, [launcher, '--output', 'json', 'documents', 'count', 'app', 'items', '--filter-file', invalidFilter], {encoding: 'utf8', env: cliEnv});
    assert.equal(rejectedFilter.status, 2);
    assert.ok(JSON.parse(rejectedFilter.stderr).error.message.includes('--filter-file: expected a JSON object'));
    const findPlan = JSON.parse(run(process.execPath, [launcher, '--output', 'json', '--dry-run', 'documents', 'find', 'app', 'items', '--limit', '7'], {env: cliEnv}));
    assert.equal(findPlan.data.command, 'documents.find');
    assert.equal(findPlan.data.executed, false);
    assert.equal(findPlan.data.requiresWriteAccess, false);
    assert.equal(findPlan.data.emptyFilter, true);
    assert.equal(findPlan.data.requestedPage.limit, 7);
    const invalid = spawnSync(process.execPath, [launcher, '--output', 'json', 'documents', 'find'], {encoding: 'utf8', env: cliEnv});
    assert.equal(invalid.status, 2);
    assert.equal(invalid.stdout, '');
    assert.equal(JSON.parse(invalid.stderr).error.code, 'validation');
    assert.ok(run(process.execPath, [launcher, 'completion', 'zsh'], {env: cliEnv}).startsWith('#compdef mongodb-cli\n'));
    console.log(`Packed ${packed.filename}; verified allowed files, native launch, JSON, Skill status, completion, and exit-code forwarding.`);
  } finally { fs.rmSync(temporary, {recursive: true, force: true}); }
}

main().catch(error => { console.error(error.message); process.exitCode = 1; });
