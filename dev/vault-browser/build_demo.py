"""Bundle the opt-in synthetic vault browser into a single offline HTML file."""

import argparse
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "vaultwarden"))

from synthetic_dataset import DatasetError, load_dataset


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="Path for the standalone HTML file")
    args = parser.parse_args()

    try:
        items = list(load_dataset().values())
    except DatasetError as error:
        parser.exit(1, f"{error}\n")

    parts = {
        "STYLE": (HERE / "demo.css").read_text(encoding="utf-8"),
        "SCRIPT": (HERE / "demo.js").read_text(encoding="utf-8"),
        # Prevent data from terminating or escaping the script element.
        "DATA": json.dumps(items).replace("<", r"\u003c"),
    }
    template = (HERE / "demo.html").read_text(encoding="utf-8")
    html = re.sub(r"@@(STYLE|SCRIPT|DATA)@@", lambda match: parts[match[1]], template)
    with args.output.open("x", encoding="utf-8") as output:
        output.write(html)


if __name__ == "__main__":
    main()
