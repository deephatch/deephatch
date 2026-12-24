"""Validate read-back observations for the offline multi-item fixture."""

from dataclasses import dataclass
from enum import Enum
import re
from types import MappingProxyType
from typing import Mapping, Optional

from .synthetic_dataset import DatasetError, load_dataset


_IDENTIFIER = re.compile(r"[a-zA-Z0-9_-]{1,128}")
_PLACEHOLDERS = ("card", "identity")
_Content = tuple[str, str, Optional[str]]


class ReadbackFailure(str, Enum):
    INCOMPLETE = "incomplete_readback"
    EXTRA_ITEM = "extra_item"
    INVALID_EVIDENCE = "invalid_evidence"
    INVALID_MANIFEST = "invalid_manifest"
    UNSUPPORTED_ITEM = "unsupported_item"
    DUPLICATE_SERVER_ID = "duplicate_server_id"
    CONTENT_MISMATCH = "content_mismatch"
    DETAIL_MISMATCH = "detail_mismatch"
    GENERATION_MISMATCH = "generation_mismatch"


class ReadbackError(Exception):
    """A categorized error suitable for aggregate offline diagnostics."""

    def __init__(self, reason: ReadbackFailure):
        super().__init__(reason.value)
        self.reason = reason


@dataclass(frozen=True, repr=False)
class ItemObservation:
    server_id: str
    kind: str
    title: str
    notes: Optional[str]
    active: bool
    personal: bool


@dataclass(frozen=True, repr=False)
class DetailObservation:
    generation: str
    requested_id: str
    item: ItemObservation


@dataclass(frozen=True, repr=False)
class ReadbackEvidence:
    generation: str
    complete: bool
    items: tuple[ItemObservation, ...]
    details: tuple[DetailObservation, ...]


@dataclass(frozen=True, repr=False)
class VerifiedGeneration:
    _generation: str
    _server_ids: Mapping[str, str]

    @property
    def item_count(self) -> int:
        return len(self._server_ids)

    def server_id(self, fixture_id: str, *, generation: str) -> Optional[str]:
        if generation != self._generation:
            return None
        return self._server_ids.get(fixture_id)


def verify_readback(evidence: ReadbackEvidence) -> VerifiedGeneration:
    """Verify listing and independently observed details against the synthetic manifest."""
    return _verify(evidence, _manifest())


def compare_fresh_generations(
    first: ReadbackEvidence, second: ReadbackEvidence,
) -> tuple[VerifiedGeneration, VerifiedGeneration]:
    """Verify two distinct generations against one logical manifest snapshot."""
    expected = _manifest()
    old, new = _verify(first, expected), _verify(second, expected)
    if old._generation == new._generation:
        raise ReadbackError(ReadbackFailure.GENERATION_MISMATCH)
    return old, new


def _manifest() -> dict[_Content, str]:
    try:
        dataset = load_dataset()
    except DatasetError:
        pass
    else:
        by_content = {
            (item["kind"], item["title"], item.get("notes")): fixture_id
            for fixture_id, item in dataset.items()
        }
        if len(by_content) == len(dataset):
            return by_content
    raise ReadbackError(ReadbackFailure.INVALID_MANIFEST)


def _valid_id(value: str) -> bool:
    return isinstance(value, str) and _IDENTIFIER.fullmatch(value) is not None


def _content(item: ItemObservation) -> _Content:
    if (
        not isinstance(item, ItemObservation) or not _valid_id(item.server_id)
        or not isinstance(item.title, str)
    ):
        raise ReadbackError(ReadbackFailure.INVALID_EVIDENCE)
    if item.active is not True or item.personal is not True:
        raise ReadbackError(ReadbackFailure.UNSUPPORTED_ITEM)
    if item.kind == "secure_note":
        if not isinstance(item.notes, str):
            raise ReadbackError(ReadbackFailure.INVALID_EVIDENCE)
    elif item.kind not in _PLACEHOLDERS or item.notes is not None:
        raise ReadbackError(ReadbackFailure.UNSUPPORTED_ITEM)
    return item.kind, item.title, item.notes


def _verify(evidence: ReadbackEvidence, expected: dict[_Content, str]) -> VerifiedGeneration:
    if (
        not isinstance(evidence, ReadbackEvidence) or not _valid_id(evidence.generation)
        or not isinstance(evidence.items, tuple) or not isinstance(evidence.details, tuple)
    ):
        raise ReadbackError(ReadbackFailure.INVALID_EVIDENCE)
    counts = (len(evidence.items), len(evidence.details))
    if evidence.complete is not True or min(counts) < len(expected):
        raise ReadbackError(ReadbackFailure.INCOMPLETE)
    if max(counts) > len(expected):
        raise ReadbackError(ReadbackFailure.EXTRA_ITEM)

    listed = {}
    server_ids = {}
    for item in evidence.items:
        content = _content(item)
        if item.server_id in listed:
            raise ReadbackError(ReadbackFailure.DUPLICATE_SERVER_ID)
        fixture_id = expected.get(content)
        if fixture_id is None or fixture_id in server_ids:
            raise ReadbackError(ReadbackFailure.CONTENT_MISMATCH)
        listed[item.server_id] = content
        server_ids[fixture_id] = item.server_id

    read_ids = set()
    for detail in evidence.details:
        if not isinstance(detail, DetailObservation) or not _valid_id(detail.requested_id):
            raise ReadbackError(ReadbackFailure.INVALID_EVIDENCE)
        if detail.generation != evidence.generation:
            raise ReadbackError(ReadbackFailure.GENERATION_MISMATCH)
        if detail.requested_id in read_ids:
            raise ReadbackError(ReadbackFailure.DUPLICATE_SERVER_ID)
        content = _content(detail.item)
        if detail.item.server_id != detail.requested_id or listed.get(detail.requested_id) != content:
            raise ReadbackError(ReadbackFailure.DETAIL_MISMATCH)
        read_ids.add(detail.requested_id)
    return VerifiedGeneration(evidence.generation, MappingProxyType(server_ids))
