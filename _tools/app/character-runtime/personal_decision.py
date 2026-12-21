"""Read-only PC decision worker. Only the desktop editor may publish a placement."""
import json
import sqlite3
import sys
from collections import defaultdict
from pathlib import Path

try:
    import numpy as np
    from scipy import sparse
    from sklearn.ensemble import ExtraTreesClassifier, RandomForestClassifier
    from sklearn.feature_extraction.text import TfidfTransformer
    from sklearn.preprocessing import normalize
    from sklearn.svm import LinearSVC
except ImportError:
    sys.exit(11)


def reader(path):
    db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
    db.execute("PRAGMA query_only=ON")
    db.execute("PRAGMA temp_store=MEMORY")
    db.execute("BEGIN")
    return db


def decide(x, y, unknown, character=False):
    if len(y) < 100 or min(sum(y), len(y) - sum(y)) < 10:
        sys.exit(12)
    options = dict(n_estimators=240, min_samples_leaf=5, max_depth=10) if character else dict(
        n_estimators=180, min_samples_leaf=6, max_depth=9)
    return np.mean([
        model(**options, random_state=42, n_jobs=2).fit(x, y).predict_proba(unknown)[:, 1]
        for model in (RandomForestClassifier, ExtraTreesClassifier)
    ], axis=0)


def characters(db, root):
    q = db.execute
    targets = dict(q("""SELECT id,series_classification_id FROM character_targets
        WHERE enabled AND NOT manual_only AND role='character'"""))
    mapped = {t for t, in q("""SELECT DISTINCT m.target_id FROM character_target_tagger_tags m
        JOIN tagger_character_vocabulary v ON m.tag=v.tag AND v.source='pixai'""")}
    covered = {a for a, in q("SELECT asset_id FROM asset_tagger_coverage WHERE source='pixai'")}
    tags = defaultdict(dict)
    for a, t, score in q("""SELECT s.asset_id,m.target_id,max(s.score)
        FROM character_target_tagger_tags m JOIN asset_tagger_character_scores s
          ON m.tag=s.tag AND s.source='pixai'
        WHERE NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits x
            WHERE x.asset_id=s.asset_id AND x.tag=s.tag AND x.state='removed')
          AND NOT EXISTS(SELECT 1 FROM character_target_tagger_tag_exclusions x
            WHERE x.target_id=m.target_id AND x.tag=s.tag) GROUP BY 1,2"""):
        if t in targets:
            tags[a][t] = score

    shadow = reader(root / ".cache/characters/s36_shadow.sqlite")
    scores = defaultdict(dict)
    for a, h, t, version, at, d, origin, native in shadow.execute("""
        SELECT asset_id,content_hash,target_id,policy_version,scored_at,knn3,origin,native_at
        FROM scores WHERE knn3 IS NOT NULL"""):
        if t in targets:
            scores[a, h, version][t] = at, d, origin, native
    shadow.close()

    def features(a, t, group, raw, live=False):
        item = json.loads(raw)
        if item.get("state") not in ("unmatched", "recommended"):
            return
        ev = item["evidence"]
        at, d, origin, native = group[t]
        peers = [v[1] for u, v in group.items()
                 if u != t and targets[t] == targets[u] and v[0] == at]
        rival = max((s for u, s in tags[a].items() if u != t), default=0)
        if live and (origin != "live" or rival >= .85 or ev.get("wholeFallback") is not False
                     or any(v[1] <= d for u, v in group.items() if u != t and v[0] == at)):
            return
        passed = item["state"] == "recommended" and ev.get("passed") and not ev.get("wholeFallback")
        return [tags[a].get(t, 0), rival, d, min(peers, default=1) - d,
                (np.median(peers) if peers else 1) - d, int(bool(passed)),
                ev.get("distance") if ev.get("distance") is not None else 1]

    # Never learn from an automatic acceptance or from scores computed after review.
    x, y = [], []
    for a, h, t, at, accepted in q("""WITH labels AS (
        SELECT d.*,min(d.created_at) OVER w first_seen,
          row_number() OVER (PARTITION BY d.target_id,d.asset_hash ORDER BY d.sequence DESC) rn
        FROM character_decisions d JOIN assets a ON a.id=d.source_asset_id AND a.content_hash=d.asset_hash
        WHERE d.origin='manual' AND a.status='normal' AND a.media_kind='image'
        WINDOW w AS (PARTITION BY d.target_id,d.asset_hash))
        SELECT source_asset_id,asset_hash,target_id,first_seen,decision='accepted' FROM labels
        WHERE rn=1 AND decision IN ('accepted','rejected')
          AND NOT coalesce(json_extract(reference_snapshot,'$.learningDisabled'),0)"""):
        if a not in covered or t not in mapped or t not in targets:
            continue
        group = next((g for v in (3, 2, 1)
                      if (g := scores.get((a, h, f"s36-knn3-v{v}"))) and t in g and g[t][0] < at), None)
        if not group:
            continue
        prior = q("""SELECT p.result_json FROM character_autotag_evidence e
            JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.target_id=?
            WHERE e.asset_id=? AND e.content_hash=? AND e.created_at<? ORDER BY e.created_at DESC LIMIT 1""",
                  (t, a, h, at)).fetchone()
        if prior and (row := features(a, t, group, prior[0])):
            x.append(row)
            y.append(accepted)

    pending, rows = [], []
    for a, h, scan, created in q("""SELECT j.asset_id,j.content_hash,e.id,e.created_at
        FROM character_autotag_jobs j JOIN character_autotag_evidence e
        USING(asset_id,content_hash,generation,source_generation)
        JOIN assets a ON a.id=j.asset_id AND a.content_hash=j.content_hash
        WHERE j.state='completed' AND a.status='normal' AND a.media_kind='image'
          AND NOT EXISTS(SELECT 1 FROM character_decisions d WHERE d.source_asset_id=a.id AND d.origin='manual')
          AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=a.id)
          AND NOT EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=a.id)
          AND NOT EXISTS(SELECT 1 FROM character_tagger_pending WHERE asset_id=a.id)
          AND NOT EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id
                         WHERE r.asset_id=a.id AND t.role='character')"""):
        group = scores.get((a, h, "s36-knn3-v3"))
        if not group or a not in covered:
            continue
        t = min(group, key=lambda u: group[u][1])
        if t not in mapped or group[t][3] < created:
            continue
        pred = q("""SELECT result_json,target_fingerprint FROM character_autotag_predictions
            WHERE evidence_id=? AND target_id=?""", (scan, t)).fetchone()
        if pred and (row := features(a, t, group, pred[0], True)):
            pending.append(row)
            rows.append(dict(asset=a, hash=h, target=t, scan=scan, fingerprint=pred[1]))
    if pending:
        for row, score in zip(rows, decide(x, y, pending, True)):
            if score >= .50:
                yield dict(row, score=score)


def tag_matrix(db, index):
    vocab, cats, ii, jj, values = {}, [], [], [], []
    for a, tag, cat, value in db.execute("""SELECT t.asset_id,t.tag,v.category,t.score
        FROM asset_auto_tags t JOIN auto_tag_vocabulary v USING(tag)
        WHERE NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits e
            WHERE e.asset_id=t.asset_id AND e.tag=t.tag AND e.state='removed')"""):
        if a in index:
            if tag not in vocab:
                vocab[tag] = len(vocab)
                cats.append(cat)
            ii.append(index[a])
            jj.append(vocab[tag])
            values.append(value)
    tags = sparse.csr_matrix((np.asarray(values, dtype='f'), (ii, jj)), shape=(len(index), len(cats)))
    return tags, np.asarray(cats, dtype=str)


def folder_model(tags, cats, labels, train):
    parts = []
    for cat, weight in [('character', 1.), ('copyright', 1.5), ('general', .65), ('artist', .35)]:
        data = tags[:, cats == cat]
        if data.shape[1]:
            parts.append(TfidfTransformer().fit(data[train]).transform(data) * weight)
    vec = sparse.hstack(parts, format='csr')
    model = LinearSVC(C=2, dual=True, max_iter=3000, tol=.001, random_state=5)
    model.fit(vec[train], labels[train])
    works = tags[:, cats == 'copyright']
    if not works.shape[1]:
        works = sparse.csr_matrix((len(labels), 1))
    col = works.argmax(axis=1).A.ravel()
    strength = works.max(axis=1).toarray().ravel()
    known = np.zeros((works.shape[1], labels.max() + 1), int)
    tagged = train[strength[train] > 0]
    np.add.at(known, (col[tagged], labels[tagged]), 1)

    def predict(test):
        scores = model.decision_function(vec[test])
        if scores.ndim == 1:
            scores = np.column_stack([-scores, scores])
        order = np.argsort(-scores, axis=1)
        top = model.classes_[order[:, 0]]
        left, right = np.take_along_axis(scores, order[:, :2], axis=1).T
        close = (vec[test] @ vec[train].T).toarray()
        nn = np.argpartition(-close, 5, axis=1)[:, :5]
        sim = np.take_along_axis(close, nn, axis=1)
        count = known[col[test]].sum(axis=1)
        eligible = (count > 0) & (strength[test] > 0)
        freq = known[col[test], top] / np.maximum(count, 1)
        guess = np.where(eligible, known[col[test]].argmax(axis=1), np.bincount(labels[train]).argmax())
        x = np.column_stack([left, left-right, (labels[train[nn]] == top[:, None]).sum(axis=1),
                             sim.max(axis=1), sim.mean(axis=1), strength[test], freq, count,
                             eligible, guess == top])
        return x, top, train[close.argmax(axis=1)]
    return predict

def artist_model(tags, cats, labels, train, style):
    y = labels[train]
    count = np.bincount(y)
    parts = [normalize(tags[:, np.isin(cats, names)]) for names in
             (['artist'], ['general'], ['character', 'copyright']) if np.isin(cats, names).any()]

    def predict(test):
        scores = style[test] @ style[train].T
        order = np.argsort(-scores, axis=1)
        best = order[:, 0]
        top = y[best]
        ref = train[best]
        equal = y[order] == top[:, None]
        ix = np.arange(len(test))
        sim = scores[ix, best]
        runner = scores[ix, order[ix, np.argmin(equal, axis=1)]]
        second = np.where(count[top] > 1, scores[ix, order[ix, 1+np.argmax(equal[:, 1:], axis=1)]], -1.)
        overlap = [np.asarray(t[ref].multiply(t[test]).sum(axis=1)).ravel() for t in parts]
        x = np.column_stack([sim, runner, sim-runner, second, count[top], equal[:, :5].sum(axis=1),
                             equal[:, :15].sum(axis=1), *overlap])
        return x, top, ref
    return predict


def classify(db, root, kind):
    folder = kind == "folder"
    records = list(db.execute("""SELECT a.id,a.content_hash,ac.classification_id,r.assignment_source,s.scope_ref
        FROM assets a LEFT JOIN asset_classifications ac ON ac.asset_id=a.id
        LEFT JOIN asset_routing_state r ON r.asset_id=a.id
        LEFT JOIN asset_artist_scope s ON s.asset_id=a.id
        WHERE a.status='normal' AND a.media_kind='image' AND a.content_hash IS NOT NULL
          AND a.import_source IS NOT 'favorite_cover' ORDER BY a.collected_at,a.id"""))
    index = {r[0]: i for i, r in enumerate(records)}
    if len(index) != len(records):
        multi = {r[0] for i, r in enumerate(records) if i != index[r[0]]}
        records = [r for r in records if r[0] not in multi]
        index = {r[0]: i for i, r in enumerate(records)}
    tags, cats = tag_matrix(db, index)
    if folder:
        allowed = set(db.execute("""WITH RECURSIVE tree(parent,id) AS (
            SELECT parent_id,id FROM classification_entries WHERE parent_id IS NOT NULL
            UNION SELECT c.parent_id,t.id FROM tree t JOIN classification_entries c ON c.id=t.parent
            WHERE c.parent_id IS NOT NULL)
            SELECT parent,id FROM tree JOIN character_series ON classification_id=id
            WHERE auto_classify AND parent NOT IN (SELECT classification_id FROM character_series)"""))
        parents = {a for a, _ in allowed}
        names, labels = np.unique([r[2] or '' for r in records], return_inverse=True)
        has = tags.getnnz(axis=1) > 0
        train = np.flatnonzero(has & np.array([bool(r[2] and not r[3]) for r in records]))
        test = np.flatnonzero(has & np.array([r[2] in parents and not r[3] for r in records]))
    else:
        cache = reader(root / ".cache/artist-style/features.sqlite")
        mean = np.frombuffer(cache.execute("SELECT value FROM meta WHERE key='mean'").fetchone()[0], '<f4')
        style = np.zeros((len(index), len(mean)), dtype='f')
        for a, blob in cache.execute("SELECT asset_id,vector FROM features"):
            if a in index:
                style[index[a]] = np.frombuffer(blob, '<f2') - mean
        cache.close()
        has = np.linalg.norm(style, axis=1) > 0
        style = normalize(style)
        bad = {i for i, in db.execute("SELECT 'artist:'||id FROM artists WHERE hidden OR reposter")}
        names, labels = np.unique([r[4] or '' for r in records], return_inverse=True)
        train = np.flatnonzero(has & np.array([bool(r[4] and not r[4].startswith('unknown:')
                                                     and r[4] not in bad) for r in records]))
        test = np.flatnonzero(has & np.array([r[4] in ('unknown:none', 'unknown:source') for r in records]))

    if not len(test):
        return
    if len(train) < 250:
        sys.exit(12)

    # Fit the confidence estimator on later examples withheld from each base model.
    def batches(tr, te):
        if len(np.unique(labels[tr])) < 2:
            sys.exit(12)
        predict = (folder_model(tags, cats, labels, tr) if folder else
                   artist_model(tags, cats, labels, tr, style))
        for i in range(0, len(te), 128):
            batch = te[i:i+128]
            yield batch, *predict(batch)

    hist, gold = [], []
    hashes = np.asarray([r[1] for r in records])
    for part in (2, 3):
        tr, te = train[:len(train)*part//4], train[len(train)*part//4:len(train)*(part+1)//4]
        tr = tr[~np.isin(hashes[tr], hashes[te])]
        for batch, x, top, _ in batches(tr, te):
            hist.extend(x)
            gold.extend(top == labels[batch])

    candidates, pending = [], []
    for batch, x, top, refs in batches(train, test):
        for i, features, winner, ref in zip(batch, x, top, refs):
            asset, h, current, _, scope = records[i]
            target = str(names[winner])
            if folder and (current, target) not in allowed:
                continue
            pending.append(features)
            candidates.append(dict(asset=asset, hash=h, target=target, previous=current if folder else scope,
                                   example=records[ref][0] if not folder else None))
    if pending:
        for row, score in zip(candidates, decide(hist, gold, pending)):
            if score >= (.50 if folder else .75):
                yield dict(row, score=score)


if __name__ == "__main__":
    root = Path(sys.argv[1])
    kind = sys.argv[2]
    db = reader(root / "library.sqlite")
    results = characters(db, root) if kind == "character" else classify(db, root, kind)
    print(json.dumps(sorted(results, key=lambda r: -r["score"]), allow_nan=False))
