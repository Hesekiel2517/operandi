"""Plasticity Push: sends the active mesh to the file open in Plasticity.

Pushing the same mesh again (in this Operandi session) updates the same
Plasticity object. Run with System > Run Script...
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if os.path.join(HERE, "python") not in sys.path:
    sys.path.insert(0, os.path.join(HERE, "python"))

from plink import config, scene, wire  # noqa: E402

s = config.load(HERE)
with wire.Session(s.pop("server")) as session:
    stable = scene.push_active(session, scene.Options(**s))
print("Pushed to Plasticity (object {}).".format(stable))
