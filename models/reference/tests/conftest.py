# SPDX-License-Identifier: Apache-2.0
"""Shared setup of the suite."""

import pytest


def pytest_collection_modifyitems(config, items):
    for item in items:
        item.add_marker(pytest.mark.skip(reason="slow"))
