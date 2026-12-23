"""Exercise local deployment rollback without signing or replacing real applications."""
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class LocalDeployTest(unittest.TestCase):
    def run_deploy(self, old_symlink=False, fail=False):
        with tempfile.TemporaryDirectory(dir=ROOT / 'tests') as temporary:
            root = Path(temporary)
            (root / 'scripts').mkdir()
            (root / 'src-tauri').mkdir()
            (root / 'bin').mkdir()
            (root / 'apps').mkdir()
            (root / 'src-tauri/tauri.conf.json').write_text(json.dumps({'productName': 'Textpad'}))
            for name in ['local-deploy.sh', 'notarize-app.sh']:
                shutil.copy2(ROOT / 'scripts' / name, root / 'scripts' / name)
            mocks = {
                'uname': 'echo Darwin',
                'xcrun': "echo '{\"status\":\"Accepted\"}'",
                'pnpm': 'mkdir -p src-tauri/target/release/bundle/macos/Textpad.app/Contents',
                'codesign': '''case "$*" in
                  *-dv*) echo 'Authority=Developer ID Application: Cyberneura K.K. (2YN5TLNQ9J)
TeamIdentifier=2YN5TLNQ9J
flags=0x10000(runtime)' ;;
                esac''',
                'ditto': '''if [ "$1" = -c ]; then
                  for arg do last=$arg; done
                  touch "$last"
                else
                  /bin/cp -R "$1" "$2"
                fi''',
                'spctl': 'exit 0',
                'mv': '''if [ "${FAIL_INSTALL:-}" = 1 ] && [ "$2" = "$DEST_DIR/Textpad.app" ] && [ "$1" != "${1%/previous.app}" ]; then
                  exec /bin/mv "$@"
                fi
                if [ "${FAIL_INSTALL:-}" = 1 ] && [ "$2" = "$DEST_DIR/Textpad.app" ]; then
                  exit 1
                fi
                exec /bin/mv "$@"''',
            }
            for name, body in mocks.items():
                path = root / 'bin' / name
                path.write_text('#!/bin/sh\nset -eu\n' + body + '\n')
                path.chmod(0o755)
            destination = root / 'apps/Textpad.app'
            if old_symlink:
                destination.symlink_to('missing-old-version.app')
            else:
                destination.mkdir()
                (destination / 'old-marker').write_text('previous version')
            environment = dict(os.environ, PATH=str(root / 'bin') + ':' + os.environ['PATH'],
                               DEST_DIR=str(root / 'apps'), FAIL_INSTALL='1' if fail else '')
            result = subprocess.run(['sh', str(root / 'scripts/local-deploy.sh')], cwd=root,
                                    env=environment, capture_output=True, text=True)
            if fail:
                self.assertNotEqual(result.returncode, 0)
                if old_symlink:
                    self.assertTrue(destination.is_symlink(), result.stderr)
                    self.assertEqual(os.readlink(destination), 'missing-old-version.app')
                else:
                    self.assertEqual((destination / 'old-marker').read_text(), 'previous version')
            else:
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue((destination / 'Contents').is_dir())
            self.assertEqual(list((root / 'apps').glob('.notarized-deploy.*')), [])

    def test_restores_directory_after_failed_install(self):
        self.run_deploy(fail=True)

    def test_restores_dangling_symlink_after_failed_install(self):
        self.run_deploy(old_symlink=True, fail=True)

    def test_installs_after_validation(self):
        self.run_deploy()
