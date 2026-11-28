"""Plasticity Refresh: brings the file open in Plasticity into the scene.

Run with System > Run Script... (Python scripting must be on). In
Plasticity, choose File > Run connection server first. Running it again
updates the same items; objects deleted in Plasticity go here too.
Settings: plasticity_settings.json next to this file (see plink/config.py).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if os.path.join(HERE, "python") not in sys.path:
    sys.path.insert(0, os.path.join(HERE, "python"))

from plink import config, scene, wire  # noqa: E402

s = config.load(HERE)
with wire.Session(s.pop("server")) as session:
    report = scene.refresh(session, scene.Options(**s))
print("Plasticity {filename}: {added} added, {updated} updated, "
      "{removed} removed, {refaceted} refaceted".format(**report))
for line in report["failed"]:
    print("Failed: " + line, file=sys.stderr)
