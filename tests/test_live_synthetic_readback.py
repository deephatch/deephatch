"""Acceptance cases with generated server IDs and independent fake detail reads."""

from dataclasses import replace
import unicodedata
import unittest

from dev.vaultwarden.synthetic_dataset import load_dataset
from dev.vaultwarden.synthetic_readback import (
    DetailObservation,
    ItemObservation,
    ReadbackError,
    ReadbackEvidence,
    ReadbackFailure,
    compare_fresh_generations,
    verify_readback,
)


NORTH = "synthetic-note-north"
SOUTH = "synthetic-note-south"
UNICODE = "synthetic-note-unicode"
CARD = "synthetic-card"


class FakeVault:
    def __init__(self, generation, fixture_order=None):
        fixture = load_dataset()
        self.generation = generation
        self.items = {
            fixture_id: ItemObservation(
                server_id=f"server-{position}", kind=fixture[fixture_id]["kind"],
                title=fixture[fixture_id]["title"], notes=fixture[fixture_id].get("notes"),
                active=True, personal=True,
            )
            for position, fixture_id in enumerate(fixture_order or fixture)
        }
        self.details = {row.server_id: replace(row) for row in self.items.values()}

    def observe(self, *, reverse=False):
        rows = tuple(sorted(self.items.values(), key=lambda row: row.title, reverse=reverse))
        return ReadbackEvidence(
            generation=self.generation, complete=True, items=rows,
            details=tuple(
                DetailObservation(
                    generation=self.generation, requested_id=row.server_id,
                    item=self.details[row.server_id],
                )
                for row in reversed(rows)
            ),
        )


class SyntheticReadbackTests(unittest.TestCase):
    def setUp(self):
        self.vault = FakeVault("generation-first")
        self.evidence = self.vault.observe()

    def failure(self, evidence, expected):
        with self.assertRaises(ReadbackError) as failure:
            verify_readback(evidence)
        self.assertIs(failure.exception.reason, expected)
        return failure.exception

    def replacing_item(self, fixture_id, **changes):
        item = self.vault.items[fixture_id]
        return replace(self.evidence, items=tuple(
            replace(row, **changes) if row.server_id == item.server_id else row
            for row in self.evidence.items
        ))

    def replacing_detail(self, fixture_id, **changes):
        item = self.vault.items[fixture_id]
        return replace(self.evidence, details=tuple(
            replace(detail, **changes) if detail.requested_id == item.server_id else detail
            for detail in self.evidence.details
        ))

    def test_matching_notes_select_each_body_by_id_after_reordering(self):
        for evidence in (self.evidence, self.vault.observe(reverse=True)):
            verified = verify_readback(evidence)
            self.assertEqual(verified.item_count, 5)
            north = verified.server_id(NORTH, generation=evidence.generation)
            south = verified.server_id(SOUTH, generation=evidence.generation)
            self.assertTrue(north != south, "duplicate titles must select distinct IDs")
            self.assertTrue(north == self.vault.items[NORTH].server_id, "wrong north item ID")
            self.assertTrue(south == self.vault.items[SOUTH].server_id, "wrong south item ID")

    def test_swapped_duplicate_title_details_fail_even_when_the_ids_match(self):
        north = self.vault.items[NORTH]
        south = self.vault.items[SOUTH]
        evidence = self.replacing_detail(NORTH, item=replace(north, notes=south.notes))
        self.failure(evidence, ReadbackFailure.DETAIL_MISMATCH)
        evidence = self.replacing_detail(NORTH, item=south)
        self.failure(evidence, ReadbackFailure.DETAIL_MISMATCH)

    def test_requires_complete_listing_and_detail_evidence(self):
        for evidence in (
            replace(self.evidence, complete=False),
            replace(self.evidence, complete=1),
            replace(self.evidence, items=self.evidence.items[:-1]),
            replace(self.evidence, details=self.evidence.details[:-1]),
        ):
            self.failure(evidence, ReadbackFailure.INCOMPLETE)

    def test_rejects_extra_rows_and_duplicate_server_ids(self):
        extra = replace(self.evidence.items[0], server_id="extra-server-item")
        self.failure(replace(self.evidence, items=self.evidence.items + (extra,)),
                     ReadbackFailure.EXTRA_ITEM)
        other_id = self.vault.items[SOUTH].server_id
        self.failure(self.replacing_item(NORTH, server_id=other_id),
                     ReadbackFailure.DUPLICATE_SERVER_ID)
        self.failure(replace(self.evidence, details=self.evidence.details + (self.evidence.details[0],)),
                     ReadbackFailure.EXTRA_ITEM)

        duplicate = (self.evidence.details[1],) + self.evidence.details[1:]
        self.failure(replace(self.evidence, details=duplicate), ReadbackFailure.DUPLICATE_SERVER_ID)

    def test_only_active_personal_notes_and_title_only_placeholders_are_supported(self):
        cases = [
            (NORTH, {"personal": False}), (NORTH, {"active": False}),
            (NORTH, {"active": 1}), (CARD, {"kind": "login"}),
            (CARD, {"notes": "unexpected detail"}),
        ]
        for fixture_id, changes in cases:
            self.failure(self.replacing_item(fixture_id, **changes), ReadbackFailure.UNSUPPORTED_ITEM)
        detail = replace(self.vault.items[CARD], notes="unexpected detail")
        self.failure(self.replacing_detail(CARD, item=detail), ReadbackFailure.UNSUPPORTED_ITEM)

    def test_expected_kind_title_and_note_body_must_match_exactly(self):
        original = self.vault.items[UNICODE]
        for fixture_id, changes in (
            (CARD, {"kind": "identity"}),
            (UNICODE, {"title": unicodedata.normalize("NFD", original.title)}),
            (UNICODE, {"notes": original.notes + " "}),
            (NORTH, {"notes": self.vault.items[SOUTH].notes}),
        ):
            self.failure(self.replacing_item(fixture_id, **changes),
                         ReadbackFailure.CONTENT_MISMATCH)

    def test_rejects_unusable_ids_and_mixed_generations(self):
        self.failure(self.replacing_item(NORTH, server_id="bad id"),
                     ReadbackFailure.INVALID_EVIDENCE)
        self.failure(replace(self.evidence, generation=""), ReadbackFailure.INVALID_EVIDENCE)
        self.failure(self.replacing_detail(NORTH, generation="generation-second"),
                     ReadbackFailure.GENERATION_MISMATCH)

    def test_fresh_generations_match_the_same_manifest_with_separate_id_mappings(self):
        other = FakeVault("generation-second", tuple(reversed(self.vault.items)))
        first, second = compare_fresh_generations(self.evidence, other.observe(reverse=True))
        north_first = first.server_id(NORTH, generation=self.vault.generation)
        north_second = second.server_id(NORTH, generation=other.generation)
        self.assertTrue(north_first != north_second, "reseed should use the observed mapping")
        self.assertTrue(
            first.server_id(SOUTH, generation=self.vault.generation)
            == second.server_id("synthetic-identity", generation=other.generation),
            "the test must exercise server ID reuse across generations",
        )
        self.assertIsNone(first.server_id(NORTH, generation=other.generation))
        self.assertIsNone(second.server_id(NORTH, generation=self.vault.generation))
        with self.assertRaises(ReadbackError) as failure:
            compare_fresh_generations(self.evidence, self.vault.observe(reverse=True))
        self.assertIs(failure.exception.reason, ReadbackFailure.GENERATION_MISMATCH)
        observed = other.observe()
        bad = replace(observed, items=observed.items[:-1])
        with self.assertRaises(ReadbackError) as failure:
            compare_fresh_generations(self.evidence, bad)
        self.assertIs(failure.exception.reason, ReadbackFailure.INCOMPLETE)

    def test_diagnostics_and_object_representations_omit_item_data(self):
        marker = "synthetic-marker-never-in-diagnostics"
        evidence = self.replacing_item(NORTH, notes=marker)
        failure = self.failure(evidence, ReadbackFailure.CONTENT_MISMATCH)
        self.assertEqual(str(failure), "content_mismatch")
        self.assertTrue(marker not in repr(failure), "failure repr exposed fixture data")
        self.assertTrue(marker not in repr(evidence), "evidence repr exposed fixture data")
        verified = verify_readback(self.evidence)
        self.assertTrue(
            self.vault.items[NORTH].server_id not in repr(verified),
            "verified receipt repr exposed the server ID",
        )
