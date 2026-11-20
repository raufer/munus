# SPDX-License-Identifier: Apache-2.0
"""hatchling's build hook for the wheel of the program.

`package.py` writes a folder that holds the program, built once for one
platform, beside a `pyproject.toml` that names this hook with two settings:
`program`, the file of the program, and `tag`, the wheel's full tag. The hook
hands hatchling the program as the wheel's one script, kept byte for byte,
and the tag; hatchling writes `METADATA`, `WHEEL`, the licence files and
`RECORD`. The wheel holds no Python, so it is not pure.
"""

import stat
from pathlib import Path

from hatchling.builders.hooks.plugin.interface import BuildHookInterface


class ProgramHook(BuildHookInterface):
    PLUGIN_NAME = "custom"

    def initialize(self, version: str, build_data: dict) -> None:
        if self.target_name != "wheel":
            raise RuntimeError("hatch_build.py: only the wheel is built, never a source distribution.")
        program = Path(self.root) / self.config["program"]
        if not program.stat().st_mode & stat.S_IXUSR:
            raise RuntimeError(f"hatch_build.py: `{program.name}` is not executable, and the wheel would install it so.")
        build_data["pure_python"] = False
        build_data["tag"] = self.config["tag"]
        build_data["shared_scripts"][str(program)] = program.name
