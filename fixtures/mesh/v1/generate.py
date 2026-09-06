"""Regenerate original analytic mesh fixtures; no third-party asset inputs."""
import json
from pathlib import Path

root = Path(__file__).resolve().parent
positions = [[-.2, 0, -.1], [.2, 0, -.1], [.2, 1.8, -.1], [-.2, 1.8, -.1],
             [-.2, 0, .1], [.2, 0, .1], [.2, 1.8, .1], [-.2, 1.8, .1]]
triangles = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4],
             [3, 7, 6], [3, 6, 2], [0, 4, 7], [0, 7, 3], [1, 2, 6], [1, 6, 5]]
fixture = dict(id="prism-metric", positions=positions, triangles=triangles,
               vertex_ids=list(range(100, 108)), face_ids=list(range(200, 212)),
               unit="meter", expected=dict(height=1.8, volume=.144,
                   section_plane=dict(origin=[0, .9, 0], normal=[0, 1, 0]), section_length=1.2))
(root / "prism-metric.json").write_text(json.dumps(fixture, indent=2) + "\n", encoding="utf-8", newline="\n")
