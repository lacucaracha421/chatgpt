"""Library Asset listings, classification membership and display projections.

The application module is supplied at registration so its shared services and
compatibility hooks are resolved at call time, including test monkeypatches.
"""
import library_search
import base64
import binascii
import json
import re
import sqlite3
from datetime import datetime, timedelta, timezone
from types import ModuleType
from typing import Literal

from fastapi import HTTPException, Header, Query

import asset_authority
import asset_filters
import asset_list_query
import album_authority
import authority
import classification_authority
import classification_snapshot
import classification_subtree
import collection_authority
import conditional
import mobile_collections
from projection_cache import ProjectionCache, heads

summary_cache = ProjectionCache()
classification_cache = ProjectionCache()


api: ModuleType


MOBILE_LIBRARY_DEFAULT_LIMIT = 50


MOBILE_LIBRARY_MAX_LIMIT = 100


def encode_mobile_cursor(sort: str, sort_at: str, asset_id: str) -> str:
    payload = json.dumps([sort, sort_at, asset_id], separators=(",", ":")).encode()
    return base64.urlsafe_b64encode(payload).rstrip(b"=").decode()


def decode_mobile_cursor(cursor: str, expected_sort: str) -> tuple[str, str]:
    """The shipped three-slot ``[sort, sort_at, asset_id]`` cursor of the Revisit listings.

    These reads have no filters and no scope slot of their own, so the legacy shape still is
    their whole cursor; ``asset_filters.decode_cursor`` is not used here.
    """
    try:
        padding = "=" * (-len(cursor) % 4)
        payload = json.loads(base64.b64decode(cursor + padding, altchars=b"-_", validate=True))
    except (binascii.Error, UnicodeDecodeError, json.JSONDecodeError, ValueError):
        raise HTTPException(status_code=400, detail="Invalid cursor")
    if (
        not isinstance(payload, list)
        or len(payload) != 3
        or not all(isinstance(value, str) and value for value in payload)
        or payload[0] != expected_sort
    ):
        raise HTTPException(status_code=400, detail="Invalid cursor")
    return payload[1], payload[2]


#: Advertised by `/v1/library/classifications?subtree_counts=1`. A client offers the
#: subtree view and the extra sort orders only after a server declares this, so an older
#: server is never sent a parameter it would silently ignore.
LIST_VERSION = 2


def list_mobile_classifications(
    authorization: str | None = Header(default=None),
    # Opt-in, so a request without it is answered byte-for-byte as before.
    subtree_counts: int = Query(default=0, ge=0, le=1),
    if_none_match: str | None = Header(default=None),
):
    api.require_auth(authorization)
    with api.get_db() as db:
        # One read transaction, because the structural tree, the assignments its counts
        # describe and the display order must all come from one state: a command committing
        # between two separate reads would ship a tree from one instant with counts from
        # another. `BEGIN` (deferred) takes the read snapshot at the first read below.
        db.execute("BEGIN")
        key = classification_cache.key(db, api.list_generation(db), subtree_counts)
        cached = classification_cache.get(key)
        if cached is not None:
            return conditional.encoded_response(cached, conditional.etag_for(cached), if_none_match)
        try:
            snapshot = db.execute(
                "SELECT payload FROM classification_snapshots WHERE singleton = 1").fetchone()
            active = authority.active_domain(db, classification_authority.DOMAIN)
            if active is not None:
                # After cutover the authority command lane is the only writer of structure,
                # so the tree itself must come from canonical state. The frozen publication
                # still supplies display position — the user's existing order — and nothing
                # else: its name/parent/kind/appearance/existence are pre-activation values
                # that accepted commands have already superseded. The sidecar is read from
                # this route's own historical display list, so its pre-cutover order holds.
                payload = json.loads(snapshot["payload"]) if snapshot is not None else {}
                items = classification_authority.compatibility_tree(
                    db, active,
                    classification_snapshot.display_order(payload.get("entries", [])))
                response = {"items": items, "published_at": payload.get("published_at")}
                if subtree_counts:
                    # Assignment is single-valued here, so a subtree total is the plain sum of
                    # the direct counts below it. `asset_count` itself stays the direct count.
                    totals = classification_subtree.subtree_totals_single(
                        {item["id"]: item["parent_id"] for item in items},
                        {item["id"]: item["asset_count"] for item in items})
                    for item in items:
                        item["total_asset_count"] = totals[item["id"]]
                    response["listVersion"] = LIST_VERSION
                    # The identity a folder command presents (create and rename go through
                    # `/v1/classifications/authority/commands`). Absent before cutover, when
                    # no client may write structure.
                    response["authority"] = {
                        "libraryId": active["libraryId"], "epoch": active["epoch"],
                        "contractVersion": active["contractVersion"]}
                body = classification_cache.put(key, conditional.encode(response))
                return conditional.encoded_response(body, conditional.etag_for(body), if_none_match)

            # Before cutover preserve the shipped snapshot projection exactly: the published
            # entries supply the tree and the replicated relations supply the counts.
            if snapshot is None:
                raise HTTPException(status_code=404,
                                    detail="No classification snapshot published yet")
            counts = {
                row["classification_id"]: row["asset_count"]
                for row in db.execute(
                    """
                    SELECT relationship.classification_id, COUNT(*) AS asset_count
                    FROM asset_classifications AS relationship
                    JOIN visible_assets AS asset ON asset.id = relationship.asset_id
                    WHERE asset.committed = 1
                    GROUP BY relationship.classification_id
                    """
                ).fetchall()
            }
            pairs = None
            if subtree_counts:
                # Legacy rows are multi-link, so distinct Assets are counted per subtree.
                pairs = [
                    (row["classification_id"], row["asset_id"])
                    for row in db.execute(
                        """
                        SELECT relationship.classification_id, relationship.asset_id
                        FROM asset_classifications AS relationship
                        JOIN visible_assets AS asset ON asset.id = relationship.asset_id
                        WHERE asset.committed = 1
                        """
                    ).fetchall()
                ]
        finally:
            db.rollback()

    payload = json.loads(snapshot["payload"])
    totals = None
    if pairs is not None:
        totals = classification_subtree.subtree_totals_distinct(
            {entry["id"]: entry.get("parentId") for entry in payload.get("entries", [])
             if isinstance(entry.get("id"), str) and entry["id"]},
            pairs)
    items = []
    for sort_index, entry in enumerate(payload.get("entries", [])):
        classification_id = entry.get("id")
        if not isinstance(classification_id, str) or not classification_id:
            continue
        items.append(
            {
                "id": classification_id,
                "kind": entry.get("kind"),
                "name": entry.get("name"),
                "parent_id": entry.get("parentId"),
                "icon_key": entry.get("iconKey"),
                "color_key": entry.get("colorKey"),
                "sort_index": sort_index,
                "asset_count": counts.get(classification_id, 0),
                **({"total_asset_count": totals.get(classification_id, 0)}
                   if totals is not None else {}),
            }
        )
    response = {"items": items, "published_at": payload.get("published_at")}
    if totals is not None:
        response["listVersion"] = LIST_VERSION
    body = classification_cache.put(key, conditional.encode(response))
    return conditional.encoded_response(body, conditional.etag_for(body), if_none_match)


def mobile_tree_membership(classification_id: str, asset_id: str, authorization: str | None = Header(default=None)):
    """Authorization evidence must use current membership and ancestry in one snapshot."""
    api.require_auth(authorization)
    with api.get_db() as db:
        db.execute("BEGIN")
        active = authority.active_domain(db, classification_authority.DOMAIN)
        if active is not None:
            # SAF tree grants are a security decision, so after cutover both the target
            # hierarchy and the Asset's one canonical assignment come from authority.
            if db.execute("SELECT 1 FROM visible_assets WHERE id=? AND committed=1",
                          [asset_id]).fetchone() is None:
                return {"is_child": False}
            target = classification_authority.classification_row(
                db, active["libraryId"], classification_id)
            if target is None or target["deleted"]:
                return {"is_child": False}
            assignment = classification_authority.assignment_row(
                db, active["libraryId"], asset_id)
            current = assignment["classification_id"] if assignment is not None else None
            seen = set()
            while current is not None and current not in seen:
                if current == classification_id:
                    return {"is_child": True}
                seen.add(current)
                row = classification_authority.classification_row(
                    db, active["libraryId"], current)
                if row is None or row["deleted"]:
                    break
                current = row["parent_id"]
            return {"is_child": False}

        # Before cutover preserve the shipped snapshot + replicated-membership behavior.
        snapshot = db.execute("SELECT payload FROM classification_snapshots WHERE singleton=1").fetchone()
        if snapshot is None:
            return {"is_child": False}
        entries = classification_snapshot.legacy_entries(snapshot["payload"])
        parents = {entry["id"]: entry.get("parentId") for entry in entries
                   if isinstance(entry, dict) and isinstance(entry.get("id"), str)}
        if classification_id not in parents:
            return {"is_child": False}
        memberships = db.execute("SELECT ac.classification_id FROM asset_classifications ac JOIN visible_assets a ON a.id=ac.asset_id WHERE a.id=? AND a.committed=1", (asset_id,)).fetchall()
        for membership in memberships:
            current = membership["classification_id"]
            seen = set()
            while current in parents and current not in seen:
                if current == classification_id:
                    return {"is_child": True}
                seen.add(current)
                current = parents[current]
    return {"is_child": False}


def _authority_memberships(db, active, rows):
    """Canonical ``classification_ids`` for a page of Assets, or None while inactive.

    After Classification cutover ``asset_classifications`` is frozen at its pre-activation
    contents, so every compatibility read that ships or filters on membership must ask the
    authority instead. ``active`` is the caller's own authority read, so the page it selected
    and the memberships it projects describe one state. ``None`` means "no active
    authority" and the caller keeps the shipped legacy behavior unchanged.
    """
    if active is None:
        return None
    memberships = classification_authority.assignment_projection_many(
        db, active["libraryId"], {row["id"] for row in rows})
    return {row["id"]: memberships.get(row["id"], []) for row in rows}


def _classified_asset_sql(active):
    if active is not None:
        return ("""EXISTS (SELECT 1 FROM classification_authority_assignments AS assignment
            WHERE assignment.library_id = ? AND assignment.asset_id = asset.id
              AND assignment.classification_id IS NOT NULL)""", [active["libraryId"]])
    return ("""EXISTS (SELECT 1 FROM asset_classifications AS relationship
        WHERE relationship.asset_id = asset.id)""", [])


def _classification_parents(db, active):
    """``{id: parent_id | None}`` for the tree the folder views are served from.

    Read inside the caller's snapshot, from the same source the tree route uses: canonical
    authority state once the domain is active, otherwise the published snapshot.
    """
    if active is not None:
        return {row["classification_id"]: row["parent_id"] for row in db.execute(
            "SELECT classification_id, parent_id FROM classification_authority_state"
            " WHERE library_id = ? AND deleted = 0", [active["libraryId"]])}
    snapshot = db.execute("SELECT payload FROM classification_snapshots WHERE singleton = 1").fetchone()
    entries = json.loads(snapshot["payload"]).get("entries", []) if snapshot is not None else []
    return {entry["id"]: entry.get("parentId") for entry in entries
            if isinstance(entry.get("id"), str) and entry["id"]}


def list_mobile_classification_assets(
    classification_id: list[str] | None = Query(default=None),
    unclassified: int = Query(default=0, ge=0, le=1),
    saved_day: str | None = Query(default=None, max_length=64),
    tag: list[str] | None = Query(default=None),
    artist: str | None = Query(default=None),
    authorization: str | None = Header(default=None),
    cursor: str | None = None,
    toc: int = Query(default=0, ge=0, le=1),
    # 1 returns every id of the listing in page order instead of a page (select-all on a client).
    ids_only: int = Query(default=0, ge=0, le=1, alias="ids"),
    # Read raw text so pages can ignore even an invalid TOC-only offset.
    utc_offset_minutes: str = Query(default="0", alias="utcOffsetMinutes"),
    if_none_match: str | None = Header(default=None),
    sort: Literal["newest", "oldest", "favorites", "random"] = "newest",
    # Only meaningful with `sort=random`: the client-chosen shuffle. The same seed always
    # yields the same order, so paging is stable; a new seed is a reshuffle.
    seed: str | None = Query(default=None, pattern="^[0-9A-Za-z]{8,64}$"),
    # 1 lists the folder and every folder below it. The direct listing stays the default.
    subtree: int = Query(default=0, ge=0, le=1),
    limit: int = Query(
        default=MOBILE_LIBRARY_DEFAULT_LIMIT,
        ge=1,
        le=MOBILE_LIBRARY_MAX_LIMIT,
    ),
    media_kind: asset_filters.MediaKind | None = Query(default=None, pattern="^(images|videos)$"),
    aspect_ratio: asset_filters.AspectRatio | None = Query(default=None, pattern="^(square|landscape|portrait)$"),
    # Bounded to the non-negative i64 range SQLite stores. `strict` is deliberately absent:
    # query parameters always arrive as text, so `0` must parse; the integer type plus the
    # bound still refuse a float, a negative value and anything outside the column's range.
    duration_ms_min: int | None = Query(default=None, ge=0, le=asset_filters.BOUND_MAX),
    duration_ms_max: int | None = Query(default=None, ge=0, le=asset_filters.BOUND_MAX),
):
    """The ordinary library gallery, with the shared media filters applied in SQL.

    Filters are evaluated by the database, before the page is cut, so `limit` counts
    matching Assets rather than post-filter survivors of an arbitrary page. The technical
    fields a user filters on — `width`, `height`, `duration_ms` — are read live from the
    canonical Asset row, and pages advertise `filterVersion` even when nothing is filtered
    so a client can tell "this server applied no filter" from "this server ignores filters".
    `toc=1` returns the full month index at `utcOffsetMinutes` (default UTC) for that
    same listing instead of a page; it accepts no cursor and is independent of the
    page limit. Pages ignore `utcOffsetMinutes`.
    `ids=1` returns `{listGeneration, totalCount, ids}`: every id of that same listing in
    page order, for selecting the whole list; it accepts no cursor and no TOC.
    """
    api.require_auth(authorization)
    if toc and cursor is not None:
        raise HTTPException(status_code=400, detail="toc and cursor are mutually exclusive")
    if ids_only and (toc or cursor is not None):
        raise HTTPException(status_code=400, detail="ids cannot be combined with toc or cursor")
    ranked = sort in asset_list_query.RANKED_SORTS
    if (sort == "random") != (seed is not None):
        raise HTTPException(status_code=422, detail="seed is required with, and only valid with, sort=random")
    if toc and ranked:
        raise HTTPException(status_code=422, detail="toc supports only the newest and oldest sorts")
    applied_offset = 0
    if toc:
        try:
            applied_offset = asset_list_query.parse_utc_offset_minutes(utc_offset_minutes)
        except ValueError as exc:
            raise HTTPException(status_code=422, detail=str(exc)) from exc
    filters = asset_filters.parse(media_kind, aspect_ratio, duration_ms_min, duration_ms_max, tag, artist)
    classifications = asset_filters.identifiers(classification_id, 8, 200)
    if subtree and (unclassified or not classifications):
        raise HTTPException(status_code=422, detail="subtree needs a classification_id and cannot be combined with unclassified")
    # Preserve the shipped cursor scope for absent/single classification requests.
    classification_id = classifications[0] if len(classifications) == 1 else list(classifications) if classifications else None
    scope_identity = {"classification_id": classification_id, "unclassified": 1} if unclassified else classification_id
    if subtree:
        # A subtree listing is a different list from the direct one, so its cursors and TOC
        # bind the mode: a direct cursor cannot be resumed here, nor this one there.
        scope_identity = {"classification_id": classification_id, "subtree": 1}
    if saved_day is not None:
        first, _, bounds = saved_day.partition(",")
        if media_kind != "images" or bounds.count(",") != 1:
            raise HTTPException(status_code=400, detail="saved_day requires images and two midnight bounds")
        _, cuts = _saved_day_bounds(first, bounds)
        scope_identity = {"scope": scope_identity, "saved_day": saved_day}
    sort_slot = asset_list_query.sort_identity(sort, seed)
    classification_clause = ""
    after = None
    if cursor is not None:
        # The cursor carries the filter identity. A cursor minted under different filters must
        # not be resumed here: it would silently walk a listing the client did not ask for.
        # The sort name is bound separately below, so changing the order is refused rather
        # than answered with a mismatched page, and an unfiltered request still accepts a
        # pre-filter `[sort, sort_at, asset_id]` cursor for the same reason.
        parsed = asset_filters.decode_cursor(cursor, "library-assets", filters,
                                             400, "Invalid cursor")
        if len(parsed) == 3:
            if unclassified or len(classifications) > 1 or subtree or ranked or saved_day is not None:
                raise HTTPException(status_code=400, detail="Invalid cursor")
            # Pre-filter layout. It has no scope slots — the classification is the parameter
            # the request arrived with — so the sort slot is all there is to bind.
            if parsed[0] != sort:
                raise HTTPException(status_code=400, detail="Invalid cursor")
            cursor_sort_at, cursor_asset_id = asset_filters.require_strings(
                parsed[1:], 400, "Invalid cursor")
        elif len(parsed) == 4:
            # New cursors bind the classification as well as the sort and filters. A shuffle
            # also binds its seed through the sort slot.
            if parsed[0] != sort_slot or parsed[1] != scope_identity:
                raise HTTPException(status_code=400, detail="Invalid cursor")
            cursor_sort_at, cursor_asset_id = asset_filters.require_strings(
                parsed[2:], 400, "Invalid cursor")
        else:
            raise HTTPException(status_code=400, detail="Invalid cursor")
        after = (cursor_sort_at, cursor_asset_id)
        if ranked:
            try:
                after = asset_list_query.ranked_after(sort, cursor_sort_at, cursor_asset_id)
            except ValueError:
                raise HTTPException(status_code=400, detail="Invalid cursor") from None

    # The scope bindings precede the shared technical filter bindings.
    filter_clause, filter_params = asset_filters.filter_clause(filters)

    with api.get_db() as db:
        # One read snapshot for the generation, the filter authority and the rows, so the
        # page's `listGeneration` names exactly the state its rows were read from.
        db.execute("BEGIN")
        generation = api.list_generation(db)
        # One authority read for both the filter and the projection, so a page cannot be
        # selected from one state and projected from another.
        active = authority.active_domain(db, classification_authority.DOMAIN)
        # Collect bindings in clause order rather than inserting at fixed indices,
        # so adding a scope predicate cannot shift a filter's bindings.
        clause_params: list[object] = []
        # Asset lifecycle (ADR-0038) is enforced by the shared `visible_assets`
        # projection, which this query reads, so there is deliberately no second
        # lifecycle predicate here: one rule means a trashed Asset cannot be hidden on
        # one route and visible on another. The projection fails closed, so an Asset
        # whose canonical row is missing is hidden rather than exposed.
        # The classifications a subtree request expands, parent-first; otherwise each stands alone.
        expanded = [[classification] for classification in classifications]
        if subtree:
            parents = _classification_parents(db, active)
            children = classification_subtree.children_of(parents)
            expanded = [classification_subtree.subtree_ids(parents, classification, children)
                        for classification in classifications]
        for members in expanded:
            # Written as a membership test over the classification's own index rather
            # than a correlated EXISTS: the planner turned the latter into a walk of the
            # whole library in sort order with one probe per Asset (about 30 ms for
            # 9,200 Assets), while this form reads the classification's Asset ids from
            # the covering index and sorts only those (about 1-2 ms at any size).
            # A direct request names one id; a subtree request names the folder and its
            # descendants, passed as one JSON array so the statement shape never grows.
            single = len(members) == 1
            if active is not None:
                # Single-valued by contract, so this is an exact equality against the
                # authority's canonical assignment rather than a legacy relation test.
                classification_clause += f"""
                    AND asset.id IN (
                        SELECT assignment.asset_id
                        FROM classification_authority_assignments AS assignment
                        WHERE assignment.library_id = ?
                          AND assignment.classification_id {"= ?" if single else "IN (SELECT value FROM json_each(?))"}
                    )
                """
                clause_params.append(active["libraryId"])
            else:
                classification_clause += f"""
                    AND asset.id IN (
                        SELECT relationship.asset_id
                        FROM asset_classifications AS relationship
                        WHERE relationship.classification_id {"= ?" if single else "IN (SELECT value FROM json_each(?))"}
                    )
                """
            clause_params.append(members[0] if single else json.dumps(members))
        if unclassified:
            classified_sql, classified_params = api._classified_asset_sql(active)
            classification_clause += f" AND NOT {classified_sql}"
            clause_params.extend(classified_params)
        if saved_day is not None:
            classification_clause += """ AND COALESCE(asset.collected_at, asset.created_at) >= ?
                                         AND COALESCE(asset.collected_at, asset.created_at) < ?"""
            clause_params.extend(cut.strftime("%Y-%m-%dT%H:%M:%S") for cut in cuts)
        where_clause = f"asset.committed = 1 {classification_clause} {filter_clause}"
        if ranked:
            liked_sql, liked_params = "0", []
            if sort == "favorites":
                # Liked Assets are the members of the Likes album. Without an active album
                # authority nothing is liked, so the order degrades to plain newest.
                albums = authority.active_domain(db, album_authority.DOMAIN)
                likes_id = (album_authority.likes_album_id(db, albums["libraryId"], require_unique=False)
                            if albums is not None else None)
                if likes_id is not None:
                    liked_sql = """EXISTS (SELECT 1 FROM album_authority_members AS liked
                        WHERE liked.library_id = ? AND liked.album_id = ?
                          AND liked.asset_id = asset.id AND liked.desired_state = 1)"""
                    liked_params = [albums["libraryId"], likes_id]
            query = asset_list_query.RankedAssetListQuery(
                "visible_assets AS asset", where_clause, clause_params + filter_params, sort,
                seed=seed, liked_sql=liked_sql, liked_params=liked_params)
        else:
            query = asset_list_query.AssetListQuery(
                "visible_assets AS asset", where_clause, clause_params + filter_params, sort,
                prefer_id_lookup=filters.artist is not None and filters.artist not in asset_filters.UNKNOWN_ARTISTS)
        cache_scope = scope_identity if unclassified or subtree or saved_day is not None else list(classifications)
        if ids_only:
            return asset_filters.search_response(
                query.ids(db, generation), filters, if_none_match,
                [cache_scope, "ids"])
        if toc:
            payload = query.toc(db, generation, lambda previous: asset_filters.encode_cursor(
                "library-assets", filters, [sort, scope_identity, *previous]), applied_offset)
            return asset_filters.search_response(payload, filters, if_none_match, cache_scope)
        rows = query.page(db, limit + 1, after)
        has_more = len(rows) > limit
        page_rows = image_text_flags(db, rows[:limit])
        memberships = {row["id"]: [] for row in page_rows}
        if page_rows:
            canonical = api._authority_memberships(db, active, page_rows)
            if canonical is not None:
                memberships = canonical
            else:
                placeholders = ",".join("?" for _ in page_rows)
                for relation in db.execute(
                    f"""
                    SELECT asset_id, classification_id
                    FROM asset_classifications
                    WHERE asset_id IN ({placeholders})
                    ORDER BY asset_id, classification_id
                    """,
                    [row["id"] for row in page_rows],
                ).fetchall():
                    memberships[relation["asset_id"]].append(relation["classification_id"])

    items = [
        {
            "id": row["id"],
            "has_image_text": bool(row["has_image_text"]),
            "contentRating": library_search.content_rating(row),
            "kind": row["kind"],
            "content_type": row["content_type"],
            "size_bytes": row["size_bytes"],
            "width": api._optional_dimension(row, "width"),
            "height": api._optional_dimension(row, "height"),
            "duration_ms": api._optional_duration_ms(row),
            "collected_at": row["collected_at"],
            "committed_at": row["committed_at"],
            "source_published_at": row["source_published_at"],
            "source_url": row["source_url"],
            "creator_name": row["creator_name"],
            "creator_handle": row["creator_handle"],
            "import_source": row["import_source"],
            "classification_ids": memberships[row["id"]],
            "original_available": bool(row["object_key"]),
            "thumbnail_available": bool(row["thumbnail_key"]),
            "committed": True,
        }
        for row in page_rows
    ]
    next_cursor = None
    if has_more and page_rows:
        last = page_rows[-1]
        key = (asset_list_query.RankedAssetListQuery.cursor_key(sort, last) if ranked
               else last["mobile_sort_at"])
        next_cursor = asset_filters.encode_cursor(
            "library-assets", filters, [sort_slot, scope_identity, key, last["id"]])
    # `listGeneration` is additive: a client binds the page to it in one round trip instead
    # of bracketing the fetch with two `/v1/library/list-generation` reads.
    return conditional.json_response(
        {"items": items, "next_cursor": next_cursor, "has_more": has_more,
         "filterVersion": asset_filters.FILTER_VERSION, "searchVersion": 1, "listGeneration": generation,
         "searchFilters": {"tag": list(filters.tags), "artist": filters.artist, "classification_id": list(classifications),
                           **({"unclassified": 1} if unclassified else {}),
                           **({"saved_day": saved_day} if saved_day is not None else {}),
                           # Echoed so a client can tell a server that applied these
                           # parameters from one that ignored them.
                           **({"subtree": 1} if subtree else {}),
                           **({"sort": sort} if ranked else {})}},
        if_none_match)


def _summary_now() -> datetime:
    """The clock the library summary reads; a seam so tests can pin "today"."""
    return datetime.now(timezone.utc)


def _summary_bound(instant: datetime) -> str:
    # Bare `YYYY-MM-DDTHH:MM:SS` in UTC. Stored sort timestamps are UTC ISO text in
    # several spellings (`...Z`, `....000Z`, `...+00:00`); every one of them at or after
    # the bound shares or exceeds this prefix, so a plain text comparison — the same one
    # the list's keyset cursor uses — includes an Asset collected exactly at midnight.
    return instant.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")


def mobile_library_summary(
    authorization: str | None = Header(default=None),
    if_none_match: str | None = Header(default=None),
    # Minutes EAST of UTC (KST = 540). This is the negation of JavaScript's
    # `Date.getTimezoneOffset()`. The day and the Monday-start week are cut at the
    # client's local midnight in this fixed offset.
    tz_offset_minutes: int = Query(default=0, alias="tzOffsetMinutes", ge=-840, le=840),
):
    """Asset and Collection counts for the tablet Home's library card.

    Asset counts read `visible_assets` with `committed = 1`, exactly the rows
    `/v1/library/assets` can list. `images` includes the stored image and animated-GIF kinds;
    `videos` includes the video kind. Dates use that list's sort key
    `COALESCE(collected_at, created_at)`. `unclassified` is a visible Asset with no
    Classification: after the classification authority is active, no assignment row with a
    non-null Classification; before it, no legacy `asset_classifications` row. Collection
    counts read the list route's served source for the four published types in the same
    transaction, excluding trashed and tombstoned works after authority activation.
    """
    # Client role (shared token, a client token or the publisher), like the media tickets.
    api.client_guard(api.get_db, api.API_TOKEN)(authorization)
    offset = timedelta(minutes=tz_offset_minutes)
    local_now = api._summary_now().astimezone(timezone(offset))
    local_midnight = local_now.replace(hour=0, minute=0, second=0, microsecond=0)
    today_start = api._summary_bound(local_midnight)
    week_start = api._summary_bound(local_midnight - timedelta(days=local_midnight.weekday()))
    with api.get_db() as db:
        db.execute("BEGIN")
        generation = api.list_generation(db)
        collection_state = collection_authority.served_state(db)
        collection_revision = (collection_state['revision'] if collection_state else
                               heads(db, ('mobile_collection_replica',)))
        key = summary_cache.key(db, generation, collection_revision, today_start, week_start, tz_offset_minutes)
        cached = summary_cache.get(key)
        if cached is not None:
            return conditional.encoded_response(cached, conditional.etag_for(cached), if_none_match)
        active = authority.active_domain(db, classification_authority.DOMAIN)
        classified_sql, classified_params = api._classified_asset_sql(active)
        # One pass over the visible library: the dated counts read the indexed sort key and
        # the classification probe is a primary-key seek per Asset.
        row = db.execute(
            f"""
            SELECT COUNT(*) AS total,
                   COALESCE(SUM(asset.kind IN ('image', 'gif', 'animated_gif')), 0) AS images,
                   COALESCE(SUM(asset.kind = 'video'), 0) AS videos,
                   COALESCE(SUM(COALESCE(asset.collected_at, asset.created_at) >= ?), 0) AS added_today,
                   COALESCE(SUM(COALESCE(asset.collected_at, asset.created_at) >= ?), 0) AS added_week,
                   COALESCE(SUM(NOT {classified_sql}), 0) AS unclassified
            FROM visible_assets AS asset
            WHERE asset.committed = 1
            """,
            [today_start, week_start, *classified_params],
        ).fetchone()
        collections = {kind: 0 for kind in ("game", "manga", "movie", "av")}
        source = mobile_collections.read_table(collection_state)
        for collection_row in db.execute(
                f"SELECT type, COUNT(*) AS total FROM {source} "
                "WHERE type IN ('game','manga','movie','av') GROUP BY type"):
            collections[collection_row["type"]] = collection_row["total"]
    payload = {
        "total": row["total"],
        "images": row["images"],
        "videos": row["videos"],
        "collections": collections,
        "addedToday": row["added_today"],
        "addedThisWeek": row["added_week"],
        "unclassified": row["unclassified"],
        "todayStart": today_start + "Z",
        "weekStart": week_start + "Z",
        "tzOffsetMinutes": tz_offset_minutes,
        "listGeneration": generation,
    }
    body = summary_cache.put(key, conditional.encode(payload))
    return conditional.encoded_response(body, conditional.etag_for(body), if_none_match)


def _optional_dimension(row, column: str) -> int | None:
    """Read an optional dimension. Unknown is ``None``, never a fabricated ``0``."""
    try:
        value = row[column]
    except (IndexError, KeyError):
        return None
    return value if isinstance(value, int) and value > 0 else None


def _optional_duration_ms(row, column: str = "duration_ms") -> int | None:
    """Like ``_optional_dimension``, but zero is a legal duration and is kept."""
    try:
        value = row[column]
    except (IndexError, KeyError):
        return None
    return value if isinstance(value, int) and value >= 0 else None


def image_text_flags(db, rows):
    if not rows:
        return []
    ids = [row["id"] for row in rows]
    present = {row[0] for row in db.execute(
        "SELECT asset_id FROM asset_image_text WHERE asset_id IN (SELECT value FROM json_each(?))",
        [json.dumps(ids)])}
    return [{**dict(row), "has_image_text": row["id"] in present} for row in rows]


def asset_image_text(asset_id: str, authorization: str | None = Header(default=None)):
    api.require_auth(authorization)
    with api.get_db() as db:
        row = db.execute("SELECT text.payload,text.digest FROM asset_image_text AS text "
                         "JOIN visible_assets AS asset ON asset.id=text.asset_id "
                         "WHERE asset.id=? AND asset.committed=1", [asset_id]).fetchone()
    if row is None:
        raise HTTPException(404, "Image text not found")
    return {"lines": json.loads(row["payload"]), "digest": row["digest"]}


def mobile_asset_item(row, classification_ids: list[str] | None = None) -> dict:
    return {
        "id": row["id"],
        # Rows from serialisers that do not attach the flag simply have no text.
        "has_image_text": bool(row["has_image_text"]) if "has_image_text" in row.keys() else False,
        "contentRating": library_search.content_rating(row),
        "kind": row["kind"],
        "content_type": row["content_type"],
        "size_bytes": row["size_bytes"],
        "width": api._optional_dimension(row, "width"),
        "height": api._optional_dimension(row, "height"),
        "duration_ms": api._optional_duration_ms(row),
        "collected_at": row["collected_at"],
        "committed_at": row["committed_at"],
        "source_published_at": row["source_published_at"],
        "source_url": row["source_url"],
        "creator_name": row["creator_name"],
        "creator_handle": row["creator_handle"],
        "import_source": row["import_source"],
        "classification_ids": list(classification_ids or []),
        "original_available": bool(row["object_key"]),
        "thumbnail_available": bool(row["thumbnail_key"]),
        "thumbnail_revision": api.thumbnail_revision(row),
        "committed": True,
    }


def _mobile_memberships(db: sqlite3.Connection, rows) -> dict[str, list[str]]:
    """Compatibility ``classification_ids`` for a set of Assets, keyed by Asset id.

    Shared by every remaining projection that ships the field, including the Character
    publication's frozen Asset payloads. After Classification cutover the authority command
    lane is the only writer, so this must read canonical assignment state: a membership
    frozen from the legacy table would keep an Asset attached to a Classification it was
    moved away from, and Character publication persists those values.
    """
    canonical = api._authority_memberships(db, authority.active_domain(
        db, classification_authority.DOMAIN), rows)
    if canonical is not None:
        return canonical
    memberships: dict[str, list[str]] = {row["id"]: [] for row in rows}
    if not rows:
        return memberships
    placeholders = ",".join("?" for _ in rows)
    for relation in db.execute(
        f"""
        SELECT asset_id, classification_id
        FROM asset_classifications
        WHERE asset_id IN ({placeholders})
        ORDER BY asset_id, classification_id
        """,
        [row["id"] for row in rows],
    ).fetchall():
        memberships[relation["asset_id"]].append(relation["classification_id"])
    return memberships


def list_mobile_library_trash(
    authorization: str | None = Header(default=None),
    cursor: str | None = None,
    limit: int = Query(default=asset_authority.DEFAULT_TRASH_PAGE, ge=1,
                       le=asset_authority.MAX_TRASH_PAGE),
):
    """Mobile Library Trash: committed `trash` Assets, newest trash first.

    Items use the mobile asset projection plus `entityRevision` (the lifecycle
    compare-and-set revision a restore command must present) and `trashedAt`. The
    envelope carries the lifecycle authority identity a command needs. Tombstoned Assets
    are never listed. While the lifecycle domain is inactive there is no server-side
    trash, so the list is empty and `active` is false.
    """
    api.require_client(authorization)
    with api.get_db() as db:
        db.execute("BEGIN")
        try:
            active = authority.active_domain(db, asset_authority.DOMAIN)
            if active is None:
                return {"active": False, "items": [], "next_cursor": None, "has_more": False,
                        "total_count": 0, "total_bytes": 0}
            position = api.decode_mobile_cursor(cursor, "trash-lifecycle-v2") if cursor is not None else None
            rows, has_more, total_count, total_bytes = asset_authority.trash_page(
                db, active["libraryId"], position, limit)
            memberships = api._mobile_memberships(db, rows)
            ratings = {}
            if rows and db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='library_asset_ratings'").fetchone():
                ids = [row["id"] for row in rows]
                placeholders = ",".join("?" for _ in ids)
                ratings = {row["asset_id"]: row["content_rating"] for row in db.execute(
                    f"SELECT asset_id, content_rating FROM library_asset_ratings WHERE asset_id IN ({placeholders})", ids)}
            rows = image_text_flags(db, [
                {**dict(row), "content_rating": ratings.get(row["id"])} for row in rows])
        finally:
            db.rollback()
    items = []
    for row in rows:
        item = api.mobile_asset_item(row, memberships.get(row["id"], []))
        item["lifecycle"] = asset_authority.TRASH
        item["entityRevision"] = row["lifecycle_revision"]
        item["trashedAt"] = row["trashed_at"]
        items.append(item)
    next_cursor = None
    if has_more and rows:
        next_cursor = api.encode_mobile_cursor("trash-lifecycle-v2", rows[-1]["trashed_at"], rows[-1]["id"])
    return {"active": True, "libraryId": active["libraryId"], "epoch": active["epoch"],
            "contractVersion": active["contractVersion"], "cursor": active["cursor"],
            "items": items, "next_cursor": next_cursor, "has_more": has_more,
            "total_count": total_count, "total_bytes": total_bytes}


#: The tablet Home month grid is six Monday-first weeks, so one read never needs more days.
SAVED_DAYS_MAX = 42
# Whole-second UTC instants, as `Date.toISOString()` writes a local midnight.
_SAVED_BOUND = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.000)?Z")


def _saved_day_bounds(first: str, bounds: str) -> tuple[list[str], list[datetime]]:
    """The local dates and their ``N + 1`` UTC cut points, or HTTP 400.

    Days are consecutive from ``first``; cut ``i`` and ``i + 1`` enclose day ``i`` exactly, so
    the client's own local midnights (23 or 25 hours at a DST change) decide every day and the
    server never guesses a zone. A day is 20 to 28 hours long.
    """
    try:
        start_date = datetime.strptime(first, "%Y-%m-%d").date()
    except ValueError:
        raise HTTPException(status_code=400, detail="from must be YYYY-MM-DD") from None
    parts = bounds.split(",")
    if not 2 <= len(parts) <= SAVED_DAYS_MAX + 1 or not all(_SAVED_BOUND.fullmatch(part) for part in parts):
        raise HTTPException(
            status_code=400, detail=f"bounds must list 2 to {SAVED_DAYS_MAX + 1} UTC instants")
    try:
        cuts = [datetime.strptime(part[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)
                for part in parts]
    except ValueError:
        raise HTTPException(status_code=400, detail="bounds must be valid UTC instants") from None
    if any(not timedelta(hours=20) <= later - earlier <= timedelta(hours=28)
           for earlier, later in zip(cuts, cuts[1:])):
        raise HTTPException(status_code=400, detail="bounds must cut consecutive local days")
    return [(start_date + timedelta(days=index)).isoformat() for index in range(len(cuts) - 1)], cuts


def mobile_saved_days(
    authorization: str | None = Header(default=None),
    if_none_match: str | None = Header(default=None),
    first: str = Query(alias="from"),
    bounds: str = Query(),
):
    """Saved images per local day, for the tablet Home month calendar (PC: ``listAssetDateBuckets``).

    ``from`` is the first local date; ``bounds`` is a comma-separated list of ``N + 1`` UTC
    instants (``N`` between 1 and 42): day ``i`` is ``[bounds[i], bounds[i + 1])``. Counts cover
    committed, non-trashed image Assets (the list's ``images`` bucket, GIF included) by the
    list's own sort key ``COALESCE(collected_at, created_at)``, read through the shared
    ``visible_assets`` projection so a trashed Asset is hidden here as on every list route.
    Every requested day is answered, with ``count`` 0 where nothing was saved.
    """
    api.client_guard(api.get_db, api.API_TOKEN)(authorization)
    dates, cuts = _saved_day_bounds(first, bounds)
    # Bare `YYYY-MM-DDTHH:MM:SS` bounds, compared as text like the summary and the keyset cursor:
    # every stored spelling at or after a bound sorts at or after it, so an Asset collected
    # exactly at midnight belongs to the day that starts there.
    ranges = json.dumps([[a.strftime("%Y-%m-%dT%H:%M:%S"), b.strftime("%Y-%m-%dT%H:%M:%S")]
                         for a, b in zip(cuts, cuts[1:])])
    kinds = asset_filters.MEDIA_KINDS["images"]
    with api.get_db() as db:
        db.execute("BEGIN")
        try:
            generation = api.list_generation(db)
            counts = {
                row["day"]: row["count"] for row in db.execute(
                    f"""
                    SELECT day.key AS day, COUNT(*) AS count
                    FROM json_each(?) AS day
                    JOIN visible_assets AS asset
                      ON COALESCE(asset.collected_at, asset.created_at) >= json_extract(day.value, '$[0]')
                     AND COALESCE(asset.collected_at, asset.created_at) < json_extract(day.value, '$[1]')
                    WHERE asset.committed = 1 AND asset.kind IN ({",".join("?" for _ in kinds)})
                    GROUP BY day.key
                    """,
                    [ranges, *kinds])
            }
        finally:
            db.rollback()
    return conditional.json_response(
        {"version": 1, "days": [{"date": date, "count": counts.get(index, 0)}
                                for index, date in enumerate(dates)],
         "listGeneration": generation},
        if_none_match)


def register(app, services):
    global api
    api = services
    app.get("/v1/library/classifications")(list_mobile_classifications)
    app.get("/v1/library/classifications/{classification_id}/contains/{asset_id}")(mobile_tree_membership)
    app.get("/v1/library/assets")(list_mobile_classification_assets)
    app.get("/v1/library/assets/{asset_id}/image-text")(asset_image_text)
    app.get("/v1/library/summary")(mobile_library_summary)
    app.get("/v1/library/saved-days")(mobile_saved_days)


def register_trash(app, services):
    global api
    api = services
    app.get("/v1/library/trash")(list_mobile_library_trash)
