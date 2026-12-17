import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'distribution'))
import atlas_parts as atlas


class AtlasPartsTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.files = [self.root / 'scene-assets' / name for name in atlas.TARGETS]
        for index, path in enumerate(self.files):
            path.parent.mkdir(parents=True)
            path.write_bytes(bytes([index]) * 16 + b'end')
        atlas.split(self.root, size=8)

    def test_roundtrip_and_cached_build(self):
        for path in self.files:
            path.unlink()
        atlas.restore(self.root)
        for index, path in enumerate(self.files):
            self.assertEqual(path.read_bytes(), bytes([index]) * 16 + b'end')
        dates = [path.stat().st_mtime_ns for path in self.files]
        atlas.restore(self.root)
        self.assertEqual(dates, [path.stat().st_mtime_ns for path in self.files])
        self.assertFalse(list((self.root / 'scene-assets').rglob('*.part*')))

    def test_invalid_parts_do_not_replace_existing_files(self):
        part = next((self.root / 'atlas-parts').rglob('*.part001'))
        part.write_bytes(b'invalid!')
        with self.assertRaises(ValueError):
            atlas.restore(self.root)
        part.unlink()
        with self.assertRaises(FileNotFoundError):
            atlas.restore(self.root)
        self.assertEqual(self.files[0].read_bytes(), bytes(16) + b'end')

    def test_update_and_local_edits(self):
        path = self.files[0]
        previous = path.read_bytes()
        path.write_bytes(b'new atlas')
        atlas.split(self.root, size=8)
        path.write_bytes(previous)
        atlas.restore(self.root)
        self.assertEqual(path.read_bytes(), b'new atlas')
        path.write_bytes(b'unpublished edit')
        atlas.restore(self.root)
        self.assertEqual(path.read_bytes(), b'new atlas')
        self.assertTrue(any(p.read_bytes() == b'unpublished edit'
                            for p in (self.root / '.atlas-backups').rglob('*.dcx')))


if __name__ == '__main__':
    unittest.main()
