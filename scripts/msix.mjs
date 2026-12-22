/**
 * Microsoft Store용 MSIX를 만듭니다. 설명은 docs/store.md에 있습니다.
 *
 *   npm run msix          스토어에 올릴 패키지. 파트너 센터의 앱 ID가 필요합니다
 *   npm run msix:test     이 PC에 설치해 볼 패키지. 앱 식별자가 달라 설치본과 섞이지 않습니다
 *
 * 결과: src-tauri/target/msix/<store|test>/GravityDue_<버전>_x64.msix (서명 없음)
 */
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const tauriDir = join(root, 'src-tauri');
const test = process.argv.includes('--test');

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

if (process.platform !== 'win32') fail('MSIX는 Windows에서만 만들 수 있습니다.');

/** 1.0.0 → 1.0.0.0. 넷째 자리는 스토어가 쓰므로 0으로 비워 둡니다 */
function packageVersion(version) {
  const m = /^(\d+)\.\d+\.\d+$/.exec(version);
  if (!m) fail(`패키지 버전으로 쓸 수 없는 버전입니다: ${version}`);
  // Windows는 0.x도 설치합니다. 막는 것은 스토어라서 시험용은 그대로 둡니다.
  if (!test && Number(m[1]) === 0) {
    fail(
      `지금 버전은 ${version}입니다. 스토어는 첫 자리가 0인 버전을 받지 않습니다.\n` +
        'package.json의 버전을 1.0.0 이상으로 올린 뒤 다시 실행해 주세요.\n' +
        '이 PC에서 시험만 하려면 npm run msix:test를 쓰세요.'
    );
  }
  return `${version}.0`;
}

const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const msixVersion = packageVersion(version);

const identity = test
  ? {
      name: 'minstaar.GravityDue.Test',
      // 서명 없는 패키지를 설치하려면 게시자에 이 OID가 있어야 합니다.
      publisher: 'CN=GravityDueTest, OID.2.25.311729368913984317654407730594956997722=1',
      publisherDisplayName: 'GravityDue Test',
      displayName: 'GravityDue Test',
    }
  : {
      name: process.env.MSIX_IDENTITY_NAME,
      publisher: process.env.MSIX_PUBLISHER,
      publisherDisplayName: process.env.MSIX_PUBLISHER_DISPLAY_NAME,
      displayName: 'GravityDue',
    };

if (!identity.name || !identity.publisher || !identity.publisherDisplayName) {
  fail(
    'MSIX_IDENTITY_NAME, MSIX_PUBLISHER, MSIX_PUBLISHER_DISPLAY_NAME을 정해 주세요.\n' +
      '파트너 센터의 앱 > 제품 ID 화면에 있는 값을 그대로 넣습니다.\n' +
      '이 PC에서 시험만 하려면 npm run msix:test를 쓰세요.'
  );
}

function makeappx() {
  const bin = join(process.env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)', 'Windows Kits', '10', 'bin');
  const found = (existsSync(bin) ? readdirSync(bin) : [])
    .filter((v) => /^10\.\d+\.\d+\.\d+$/.test(v) && existsSync(join(bin, v, 'x64', 'makeappx.exe')))
    .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }))
    .at(-1);
  if (!found) fail('makeappx.exe를 찾지 못했습니다. Windows SDK를 설치해 주세요.');
  return join(bin, found, 'x64', 'makeappx.exe');
}

const packer = makeappx();
const out = join(tauriDir, 'target', 'msix', test ? 'test' : 'store');
const layout = join(out, 'layout');
rmSync(out, { recursive: true, force: true });
mkdirSync(join(layout, 'Assets'), { recursive: true });

// 1. 실행 파일. 번들러를 돌리지 않으므로 NSIS 설정과 업데이트 서명 키는 쓰이지 않습니다.
const args = [join(root, 'node_modules', '@tauri-apps', 'cli', 'tauri.js'), 'build', '--no-bundle'];
if (test) {
  // 식별자가 저장 위치와 단일 실행 잠금을 정합니다. 바꿔야 쓰던 설치본과 섞이지 않습니다.
  const config = join(out, 'tauri.test.json');
  const base = JSON.parse(readFileSync(join(tauriDir, 'tauri.conf.json'), 'utf8'));
  const [window] = base.app.windows;
  writeFileSync(
    config,
    JSON.stringify({
      identifier: `${base.identifier}.msixtest`,
      app: {
        // 다른 프로그램이 Ctrl+Alt+G를 쥐고 있어도 단축키를 시험할 수 있게 합니다.
        security: {
          capabilities: [
            'default',
            {
              identifier: 'msix-test',
              windows: ['main'],
              permissions: ['global-shortcut:allow-register', 'global-shortcut:allow-unregister'],
            },
          ],
        },
        windows: [
          {
            ...window,
            title: 'GravityDue Test',
            // 앞쪽은 Tauri 기본값입니다. 뒤쪽으로 웹뷰에 붙어 기능을 시험합니다.
            additionalBrowserArgs:
              '--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port=9333',
          },
        ],
      },
    })
  );
  args.push('--config', config);
}
execFileSync(process.execPath, args, { cwd: root, stdio: 'inherit' });
copyFileSync(join(tauriDir, 'target', 'release', 'gravitydue.exe'), join(layout, 'gravitydue.exe'));

// 2. 매니페스트와 그림
const values = {
  IDENTITY_NAME: identity.name,
  PUBLISHER: identity.publisher,
  PUBLISHER_DISPLAY_NAME: identity.publisherDisplayName,
  DISPLAY_NAME: identity.displayName,
  VERSION: msixVersion,
};
const escapeXml = (s) =>
  s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const manifest = readFileSync(join(tauriDir, 'windows', 'msix', 'AppxManifest.xml'), 'utf8')
  // 머리말 주석의 {{이름}}까지 자리로 읽지 않게 영문 대문자만 봅니다.
  .replace(/\{\{([A-Z_]+)\}\}/g, (_, key) => escapeXml(values[key]));
writeFileSync(join(layout, 'AppxManifest.xml'), manifest);
for (const name of [
  'StoreLogo.png',
  'Square44x44Logo.png',
  'Square71x71Logo.png',
  'Square150x150Logo.png',
]) {
  copyFileSync(join(tauriDir, 'icons', name), join(layout, 'Assets', name));
}

// 3. 포장. makeappx가 매니페스트도 함께 검사합니다.
const msix = join(out, `GravityDue_${msixVersion}_x64.msix`);
execFileSync(packer, ['pack', '/o', '/d', layout, '/p', msix], { stdio: 'inherit' });
console.log(`\n${msix}`);
