"""Pure synthetic tests of provisional package construction, not native QA."""
import hashlib
import pathlib
import struct
import tempfile
import unittest
import zipfile
import rc3_freeze_protected_build as freeze

def fake_setup():
    x=bytearray(512);x[:2]=b"MZ";struct.pack_into("<I",x,0x3c,0x40)
    x[0x40:0x44]=b"PE\0\0"
    struct.pack_into("<HH",x,0x44,0x14c,11)
    struct.pack_into("<HHH",x,0x40+20,224,0x102,0x10b)
    return bytes(x)

class OldStub:
    def is_pe(self,raw):return raw.startswith(b"TEST-AMD64")
    def extract_sidecar(self,raw,digest,size):
        if raw!=b"TEST-AMD64 APP":raise ValueError("Synthetic sidecar mismatch")
        if digest!=freeze.SIDE_SHA or size!=freeze.SIDE_SIZE:raise ValueError("Wrong pin")
        return b"fixture-only"

def finish(root,mutate=None):
    files={freeze.RAW[0]:b"TEST-AMD64 APP",
           freeze.RAW[1]:b"TEST-AMD64 UPDATER",
           freeze.RAW[2]:b"TEST-AMD64 UPDATER",
           freeze.RAW[3]:fake_setup()}
    if mutate:mutate(files)
    for name,raw in files.items():(root/name).write_bytes(raw)
    with zipfile.ZipFile(root/freeze.RAW[-1],"w") as archive:
        for name in freeze.RAW[:3]:archive.writestr(name,files[name])
    files[freeze.RAW[-1]]=(root/freeze.RAW[-1]).read_bytes()
    (root/"SHA256SUMS.txt").write_bytes("".join(f"{freeze.sha(files[name])}  {name}\n"
                                                for name in freeze.RAW).encode())
    return files

class FreezeConstructionTests(unittest.TestCase):
    def test_provisional_setup_shape(self):
        raw=fake_setup()
        self.assertTrue(freeze.is_provisional_inno(raw))
        for offset in (0,0x3c,0x40,0x44,0x46,0x54,0x56,0x58):
            mutation=bytearray(raw);mutation[offset]^=1
            with self.subTest(offset=offset):self.assertFalse(freeze.is_provisional_inno(mutation))
        self.assertFalse(freeze.is_provisional_inno(b"MZ"))

    def test_fake_package_positive_and_crlf(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp);files=finish(root)
            self.assertEqual(freeze.verify_distribution(root,OldStub()),files)
            summary=root/"SHA256SUMS.txt"
            summary.write_bytes(summary.read_bytes().replace(b"\n",b"\r\n"))
            self.assertEqual(freeze.verify_distribution(root,OldStub()),files)

    def test_fake_negative_app_recovery_setup(self):
        for name,content in ((freeze.RAW[0],b"other"),(freeze.RAW[1],b"TEST-AMD64 mismatch"),
                             (freeze.RAW[3],b"not a setup")):
            with tempfile.TemporaryDirectory() as tmp,self.subTest(name=name):
                root=pathlib.Path(tmp);finish(root,lambda f:f.__setitem__(name,content))
                with self.assertRaises(ValueError):freeze.verify_distribution(root,OldStub())

    def test_fake_negative_extra_checksum_portable(self):
        for case in ("extra","checksum","portable","missing"):
            with tempfile.TemporaryDirectory() as tmp,self.subTest(case=case):
                root=pathlib.Path(tmp);finish(root)
                if case=="extra":(root/"unexpected.txt").write_bytes(b"x")
                if case=="checksum":(root/"SHA256SUMS.txt").write_bytes(b"bad")
                if case=="portable":
                    with zipfile.ZipFile(root/freeze.RAW[-1],"w") as z:
                        z.writestr(freeze.RAW[0],b"other")
                if case=="missing":(root/freeze.RAW[2]).unlink()
                with self.assertRaises(ValueError):freeze.verify_distribution(root,OldStub())

if __name__=="__main__":unittest.main()
