"""Use an in-memory stand-in, never touch a developer's real credentials."""
from pathlib import Path
import sys
import tempfile
from threading import Event
import unittest

from desktop import Desktop, publish
from shachofen import Shachofen

api = Shachofen(Path(sys.argv.pop(1)).resolve(strict=True))


class Memory:
    def __init__(self):
        self.items = {}

    def set_password(self, service, name, value):
        self.items[service, name] = value

    def delete_password(self, service, name):
        del self.items[service, name]

    def get_password(self, service, name):
        return self.items.get((service, name))


class Files(unittest.TestCase):
    def test_cancel_during_store(self):
        stop = Event()

        class CancelStore(Memory):
            def set_password(self, *args):
                super().set_password(*args)
                stop.set()

        store = CancelStore()
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaises(InterruptedError):
                Desktop(api, store, "test").encrypt(b"test", Path(root, "a"), stop)
            self.assertFalse(store.items)
            self.assertFalse(list(Path(root).iterdir()))

    def test_files(self):
        stop = Event()
        worker = Desktop(api, Memory(), "test")
        with tempfile.TemporaryDirectory() as root:
            a, b = Path(root, "a"), Path(root, "b")
            name = worker.encrypt(b"demo", a, stop)
            wire = a.read_bytes()
            with self.assertRaises(FileExistsError):
                worker.encrypt(b"new", a, stop)
            self.assertEqual(list(worker.store.items), [("test", name)])
            self.assertEqual(a.read_bytes(), wire)
            with self.assertRaises(RuntimeError):
                worker.decrypt(name, wire[:-1], b, stop)
            self.assertFalse(b.exists())
            worker.decrypt(name, wire, b, stop)
            with self.assertRaises(FileExistsError):
                publish(b, b"oops", stop)
            self.assertEqual(b.read_bytes(), b"demo")
            stop.set()
            with self.assertRaises(InterruptedError):
                publish(Path(root, "c"), b"cancelled", stop)
            self.assertEqual(set(Path(root).iterdir()), {a, b})


if __name__ == "__main__":
    unittest.main()
