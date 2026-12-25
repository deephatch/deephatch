"""Read the development-only multi-item vault fixture into a fresh snapshot."""

import json
from pathlib import Path
import re


_MANIFEST = Path(__file__).with_name("synthetic-dataset.json")
_FIXTURE_ID = re.compile(r"synthetic-[a-z0-9]+(?:-[a-z0-9]+)*")
_ITEM_FIELDS = {"id", "kind", "title"}
_FIELDS_BY_KIND = {
    "secure_note": _ITEM_FIELDS | {"notes"},
    "card": _ITEM_FIELDS,
    "identity": _ITEM_FIELDS,
}
_INVALID = "Synthetic vault dataset is invalid."
_UNAVAILABLE = "Synthetic vault dataset is unavailable."


class DatasetError(Exception):
    """A fixed diagnostic safe to display in developer tooling."""


def _unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise DatasetError(_INVALID)
    return fields


def _index_items(items):
    if not isinstance(items, list) or not items:
        raise DatasetError(_INVALID)
    dataset = {}
    for item in items:
        if not isinstance(item, dict) or not all(
            isinstance(value, str) and value.strip() for value in item.values()
        ):
            raise DatasetError(_INVALID)
        fixture_id = item.get("id", "")
        if (
            set(item) != _FIELDS_BY_KIND.get(item.get("kind"))
            or not _FIXTURE_ID.fullmatch(fixture_id)
            or fixture_id in dataset
        ):
            raise DatasetError(_INVALID)
        dataset[fixture_id] = item
    return dataset


def load_dataset() -> dict[str, dict[str, str]]:
    """Return an independent snapshot indexed by fixture IDs in manifest order."""
    try:
        return _index_items(json.loads(
            _MANIFEST.read_text(encoding="utf-8"), object_pairs_hook=_unique_fields,
        ))
    except OSError:
        message = _UNAVAILABLE
    except (UnicodeError, ValueError, RecursionError, DatasetError):
        message = _INVALID
    # Raise outside the handler so parser and filesystem exceptions are absent.
    raise DatasetError(message) from None


_DEMO_DETAILS = Path(__file__).with_name("demo-details.json")
_DEMO_KEYS = {
    "card": {"cardholderName", "brand", "number", "expMonth", "expYear", "code"},
    "identity": {
        "firstName", "lastName", "email", "phone", "company", "address1",
        "city", "state", "postalCode", "country",
    },
}


def load_demo_details() -> dict[str, dict[str, str]]:
    """Validate offline examples independently of the live provisioning manifest."""
    try:
        details = json.loads(
            _DEMO_DETAILS.read_text(encoding="utf-8"), object_pairs_hook=_unique_fields,
        )
        if not isinstance(details, dict) or details.keys() != _DEMO_KEYS.keys():
            raise DatasetError(_INVALID)
        for kind, fields in details.items():
            if not isinstance(fields, dict) or fields.keys() != _DEMO_KEYS[kind]:
                raise DatasetError(_INVALID)
            for value in fields.values():
                if (not isinstance(value, str) or not value.strip()
                        or len(value.encode("utf-8")) > 512
                        or re.search(r"[\x00-\x1f\x7f-\x9f]", value)):
                    raise DatasetError(_INVALID)
        return details
    except OSError:
        message = _UNAVAILABLE
    except (UnicodeError, ValueError, RecursionError, DatasetError):
        message = _INVALID
    raise DatasetError(message) from None
