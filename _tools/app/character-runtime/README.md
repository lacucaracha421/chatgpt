# Character runtime — frozen inference and native scan

`worker.py` is the independent Batch 1 parity worker. The product uses the separate
`scan_worker.py` protocol only through the Rust native owner; renderers never receive
filesystem/model paths. Verification commands in this document use fixtures or explicitly
configured runtime inputs and must not be pointed at the production library without
separate user authorization. Workers read native-supplied images/models and write JSON
lines to stdout.
It never imports the experiment, downloads models, accesses SQLite, or changes
classification membership. Product scope enforcement belongs to the Rust
native owner: the selected classification's recursive subtree, with a separate
character relation. Do not expose this path-based protocol to the renderer or HTTP.

## PC personal classification

The native PC editor embeds `personal_decision.py` separately from the scan
protocol. In Settings → 자동 작업 → 개인 분류, select a local Python executable
with the packages in [requirements-personal.txt](requirements-personal.txt).
Without a selection the editor tries the configured recognition interpreter.
The selection belongs to this computer and library. A separate virtual
environment keeps these packages independent of the detector and encoder.

후보 분석 runs a local batch on demand. The worker opens SQLite read-only,
trains from the current library and returns candidates. It saves no weights
and cannot assign items through the worker protocol. Scores are ensemble
votes, not measured accuracy. Each model averages a random forest and
extremely randomized trees.

| Mode | Inputs | Action |
| --- | --- | --- |
| Character | Manual labels, stored PixAI and native evidence, S36 distances and margins | One visual winner per image from 50 points. Exclude references, conflicts and manual decisions. Allow an existing automatic unassigned placement in the same series. |
| Folder | Automatic tags, weighted TF-IDF and a linear SVM, with confidence learned from chronological holdouts | With broad folder recognition enabled, propose descendant series from 50 points. Batch from 95 points. |
| Artist | Stored style vectors and tag overlap with known examples, with chronological holdouts | Show unknown artists from 75 points for individual confirmation only. |

The editor validates each action in a write transaction. 적용 기록 shows
reversible decisions for the selected mode. Character placements use the
existing decision log. The same PC keeps folder and artist receipts in
library machine settings. A changed placement or a later correction can
invalidate a receipt. Undo does not move or delete original files.

## Desktop recognition

The scan worker requires the pinned S36 encoder and the existing character
detector. It ignores root-level B36 weights and uses the validated S36 cache
for both references and queries. Manual regions retain the detector identity.
A new scan fingerprint prevents reuse of old comparison results. Legacy
offline commands and historical records can still refer to retired models.

PixAI is the only scheduled name tagger. The v1.0 export takes the manifest,
target mapping, PixAI backfill and daily chunks. Old dual-source imports can
still be read. PixAI also supplies the independent image signal for head matches.
A weak or missing name cannot revoke membership. Claude is not scheduled.

### Optional Haruka review

Place `haruka.onnx` and `haruka-tags.json` in the configured `augmentation`
directory or next to `haruka_review.py`. Use the ONNX file and metadata from
[the pinned revision](https://huggingface.co/KaraKaraWitch/haruka-tagger/tree/a65f3de8a32da3a40eec6b41bd45b47ad1a1e7be).
To reproduce the compact UTF-8 index from the parsed metadata `meta`, use

```python
tags = {name: int(i) for i, name in meta["idx_to_tag"].items()
        if meta["tag_to_category"][name] == "character"}
Path("haruka-tags.json").write_bytes(json.dumps(tags, separators=(",", ":"), sort_keys=True).encode())
```

The runtime verifies both digests locally. For live image queries with a mapped
name, a logistic estimate from manual history and current PixAI scores selects
uncertain pairs (0.30 to below 0.95) or close visual matches (distance at most
0.16 with PixAI below 0.30 and estimate below 0.95). One pass covers all
eligible names. Haruka scores of at least 0.35 can add a review candidate.
They never change the S36 verdict, learning counts or placement. Missing
resources skip this pass. Batch history and cache-only requests do not run it.

### Work and character suggestions

The image inspector and visual discovery can run `haruka_suggestions.py` on
one to three originals using the same weights. The worker compares the results
with saved PixAI tags. A group needs a majority and no conflicting suggestions.
Without a usable name, a work needs a Haruka score of at least 0.60 on a
majority of examples, including when a name is hidden or disputed.
The inspector runs on request. Visual discovery automatically checks the first
three selected images and prepares the next group while the user reviews the
current one. Suggested names appear only in untouched drafts. Registration
requires confirmation and keeps the source series and checked originals.

The Korean index in `src/characters/modelNamesKo.json` covers the union of
PixAI and Haruka character tags. Exact source tags remain the identifiers.
Translations can collide, and estimated spellings are flagged in the review.
See `public/character-names-NOTICE.txt` for attribution and licensing.

The packaged `haruka-works.json` contains copyright indices from the same
Apache-2.0 revision linked above. Reproduce the checked bytes with

```python
works = {name: int(i) for i, name in meta["idx_to_tag"].items()
         if meta["tag_to_category"][name] == "copyright"}
Path("haruka-works.json").write_bytes(json.dumps(
    works, separators=(",", ":"), sort_keys=True, ensure_ascii=False).encode())
```

### Personal review evidence

The single and batch S36 workers attach `localVisual` evidence for targets with
at least three independent, manually confirmed single-person examples. Each
source group contributes once. The query group, conflicting groups, automatic
labels and cleared examples are excluded. Once three manual rejection groups
exist, each rejected image supplies its closest person per query crop. The
positive and negative distances are compared on that same crop. The best
positive crop and the best margin crop are recorded separately.

The PC stores this evidence in `local_visual_v1` in the disposable S36 cache.
Existing scores need no migration. The review reader joins the current PixAI
scores after scope and manual filters, including when tagging finishes later.
It marks agreement only for a strong name, a close visual match, an uncontested
crop and a positive margin on that crop. Missing tags are unknown. Older scores
can rank by tag and distance until a normal scoring pass adds feedback evidence.
Visual evidence reflects the manual history at scoring time.

### Additional match verification

The desktop verification queue is a separate read of `local_visual_v1`.
Neither check changes a canonical score, verdict, automatic placement or
readiness count. Only an explicit user decision enters manual history. The
worker recomputes evidence from available history at scoring time. Old cache
rows without verification evidence stay out until a normal scan or an
explicit existing-image analysis scores them again.

* Personal learning fits a balanced ridge classifier on unit S36 vectors from
  at least five independent single-person acceptances and five single-person
  rejections. The query group is excluded. The class midpoint centers the
  data and the regularization coefficient is one. A score of at least 0.5
  requires a positive-gallery distance at most 0.12.
* Multi-person comparison requires five positive groups, at least two peers,
  a distance at most 0.16 and a median peer lead of at least 0.07. With three
  or more single-person rejections the positive neighbors must be closer.
  The reader requires a current PixAI score of at least 0.98 for a linked name.
* Both checks require a lead of at least 0.02 over competing characters on
  the same person, including overlapping detections. The review reader uses
  the existing 100 prior manual rejection gate and checks previous decisions.
  A pair meeting both rules is shown once with its selected person box.

### Optional Anime Head pass

The PC worker looks for `head_detect_v2.0_m_yv11.onnx` in the configured
`augmentation` directory or alongside `anime_head.py`. The optional model is
[pinned to this revision](https://huggingface.co/deepghs/anime_head_detection/tree/06604feee81983792a57c21081e539c0ae229833/head_detect_v2.0_m_yv11)
and verified by SHA-256. The app never downloads it. Without the file the
ordinary recognition path stays available.

For an initial image import, the worker compares head and shoulder crops
even when the body and head counts agree or there are more than two bodies.
Other source queries use the extra pass when one or two body regions
miss a head or when the body detector falls back. The worker trims
the side of a crop overlapping a neighboring head (IoU at least 0.10),
keeping the detected head itself intact. Each crop can suggest
one target with at least three independent examples, distance at most 0.16
and a lead of at least 0.02 over the next eligible target. Each target gets
at most one review row. Extra vectors remain in memory and never replace the
canonical gallery, scores or publication verdict. Cached-only queries never
open source files. The reader requires matching hash, policy and scoring
time, so old scores do not need a migration or a historical rescan.

Head comparisons use the same resolved references and manual witnesses as
the body pass, with one vote per source group. When the top two names are
too close, discard identical vectors from their shared groups for that
comparison. Both sides still need three independent votes. The original
winner must clear the distance and lead limits against the revised rival
and every other candidate. This retry only affects head recommendations.

When a live image has no body crop, a successful Anime Head pass can also
recover one or more people for ordinary review. Each head competes against
the full available roster before previously judged pairs are hidden. The
winner needs at least three distinct source groups, distance at most 0.16
and a lead of 0.02. Without a rival the head limit is 0.12.

If the detector ran and found zero heads, one whole-frame match can enter
review only with a rival and current PixAI coverage. The reader requires
a strong single-person tag and suppresses text, screenshots, no-person and
multiple-person signals. A missing detector produces no recovery. Both
paths leave the body scores empty. History batches are unchanged.

### Additional placements on import

Only generation one of a new ingestion job can opt in. The queue records
that choice across restarts. For each head, S36 ranks manual single-person
examples grouped by source and excludes the query group. The winner needs
three independent examples, distance at most 0.16 (0.12 without rivals)
and a lead of 0.02. Both dimensions must reach 36 pixels. Area must reach
0.8% of the image and one quarter of the largest head area.

Haruka must identify that same person with score at least 0.85 and a lead
above 0.15. A unique Korean vocabulary entry can supply a missing binding
only if no explicit binding exists. Publication also requires a strong
PixAI name or an agreed work with no conflicting name. Native code checks
live scope, revision, prior decisions, vetoes and tag edits again, including
when PixAI arrives after the head pass. The extra evidence never changes
canonical body scores or trains a gallery.

An optional library-specific `.cache/characters/head-review-v1.json` supplies
previously evaluated pairs to the verification page only. The reader checks
library identity, series, target, asset hash, bounds and past decisions.
Opening the page never registers these candidates or imports them into the
score cache.

Run the offline comparison from this directory with the character Python environment.

```text
python -B local_identity_eval.py --database PATH_TO_SNAPSHOT --features S36_HASH_DIRECTORY
```

This reads SQLite and existing S36 vectors only. It prints aggregate counts,
including a separate low or absent PixAI subset. Compare positive-distance
and rejection-margin rankings on the same pairs. Gallery events must predate
the first human judgment of a pair. Final human labels, current tag mappings
and source groups are retrospective. These counts measure ranking on known
examples. They cannot estimate precision on unreviewed automatic placements.
Before changing placement, sample new arrivals independently of the review
queue, including images without proposals and characters without tag links.

## Visual discovery for unnamed characters

In the desktop review overview, start a scan from the new character suggestions
header. The native reader supplies only eligible images inside registered series.
It excludes assigned images, references, completed reviews, excluded folders and
assets, and strong tags linked to a known target. The worker has no database
connection. It reads validated S36 features and can encode missing entries from
temporary hash-checked source copies without filling the production cache.

Within each series, newest first in windows of 2,048 images, use a single detected
person from one representative per post or near-duplicate group. Merge the closest
pairs up to distance 0.10 only if all cross-distances stay at or below 0.14.
Groups have 2–200 images and show central examples first. This can fragment one
identity or miss characters seen only in crowds, one source, or separate windows.
A group can also depict a character already registered under another name.

The optional name scan keeps the visual groups and considers unused single-person
representatives in the same window. An exact name tag can extend one group or
create a separate group of at least two. Conflicting names block extensions.
In new or extended groups of three or more, images with no neighbor within
distance 0.20 start unchecked. They remain visible for review. Only raw scores
are cached by image digest under `.cache/characters/haruka-discovery-v1`.
Inspector requests can reuse them. Change the cache version when the pinned
weights, vocabulary, or preprocessing changes.

Matching name tags come first when available, followed by visual matches.
Rank all remaining groups in the same series, including across clustering windows,
by S36 distance between normalized group means. Name-only additions do not
change the original visual centers. New groups use their initially selected
images when available. Only the first three within 0.13 can earn a visual
recommendation badge. Conflicting name tags suppress the badge while keeping
the group available for manual selection.
Switching groups resets the horizontal list to the beginning. The library's group
membership and the left list order are unchanged. The user can select several
groups and submit one name. The selection alternates
between groups so reference slots include multiple appearances. Image exclusions
persist while switching groups and expanding by name. Each chosen group
must contribute at least one image, with at
most 200 images in total.

Scanning leaves library assignments unchanged. After confirmation the native
transaction rechecks scope, assignment and content hashes. Creating a character
saves up to eight references. Fewer than five leave the character manual.
Appending to an existing character checks the target revision and series and
records accepted images without replacing references. The optional name link
is saved in the same transaction. No history sweep runs.

Run the label-blind evaluation from this directory with a database snapshot and
its matching S36 feature directory. Run development before fixing the thresholds
and keep the held-out series out of that decision.

```text
python -B character_discovery_eval.py --database SNAPSHOT --features HASH_DIRECTORY --split development
python -B character_discovery_eval.py --database SNAPSHOT --features HASH_DIRECTORY --split heldout
```

The evaluation uses current single-character manual assignments with matching
hashes. Names are not inputs to clustering. It reports clean groups, correct
within-group pairs, possible same-character pairs and image coverage. The
noStrongTag subset is clustered separately without any name score at or above
0.85. For the deployed thresholds, splitPairs counts distinct pairs of pure
groups with the same identity. relatedPairs counts unique suggested pairs in
either direction. correctRelated is their intersection. suggestedSplitGroups
counts split groups that have at least one correct outgoing suggestion.
The previous and nearest metrics compare first hits, top-three hits and the sum
of one-based positions of the first correct match on these same split groups,
including those without a strong recommendation.
These measures do not establish ground truth for live unnamed groups.

## Standalone learned classifier

[CLASSIFIER.md](CLASSIFIER.md) documents the opt-in S36 plus per-character learned
head CLI. It supports local extraction, grouped training/calibration, held-out
replay and image-to-JSON predictions. It is **shadow-only**, is not imported by the
native scan worker, and does not publish or change production classifications.

## Conditional native augmentation (opt-in)

The incremental queue can now retain every native acceptance and add a character
when a recall-calibrated S36 learned head supports a detected person, even with
zero B36 reference votes, with no overlapping strong-native or ready-head rival. Manual accepted/rejected/cleared decisions and reference-self guards still
win. Full manual scans remain native-only.

This path is **off by default**. In **Settings → General → Character omission
augmentation** (`캐릭터 누락 보완`), use the on/off toggle; there is no model picker.
When no explicit model path is saved, the runtime resolves
`<configured models>/augmentation/model_feat.onnx` and keeps augmentation disabled.
Provisioning that file does not enable classification. Disabling retains the path
for later use. The UI reports model availability separately from learned-head
readiness, validates the worker before enabling, and never starts a full historical
sweep. Validation failure leaves settings intact.

Settings persist in the existing machine-local `character-runtime.json`:
`augmentation_model` retains the absolute model path and `augmentation_disabled`
stores the off switch. Legacy files with a model path and no off switch keep their
previous behavior. `LAKOMICS_CHARACTER_AUGMENTATION_MODEL` still overrides these
fields; the UI explains this and locks changes while that override is present.
The path must point to the pinned S36 ONNX weights (SHA256
`484ad463f569ab95308cf47e91ba358b01c40bc53289b90b950b94fcde7f2628`).
Keep S36 under `augmentation/model_feat.onnx`. A missing encoder stops
the primary scanner. No weights are downloaded by the app.

Heads are built locally from current manual labels and seed references, not from
experimental CV fold artifacts or previous automatic acceptances. Unknown
memberships and cleared decisions never become negatives; supporting references
without manual labels supply no training truth. Each source group gets one vote;
PDQ whole/cropped near-duplicate groups remain in one deterministic 60/20/20
train/calibration/held-out split, and reference groups are training-only. A head
requires separate calibration groups with at least one positive and two negatives.
Threshold candidates are 0.5 and unique calibration bag-max logistic scores at
least 0.5. Eligible thresholds recover at least one positive, have positive
`TP - 2*FP` utility, and allow at most `max(1, floor(negative_count / 10))` errors.
Selection maximizes `(TP - 2*FP, -FP, threshold, TP, FP)`. There is no additional
B36-support or zero-error incremental-gain gate. Logistic scores are not calibrated
identity probabilities. This recall tradeoff permits occasional false positives;
calibration is not a guarantee of production accuracy, especially for unlabelled
companions. The standalone classifier's strict calibration is unchanged.

Cold preparation never runs inside an image classification job. Until a matching
head is ready, the native result alone is published. The existing queue consumer
prepares the latest requested scope only when no native jobs or historical refresh
remain. Each idle turn captures or extracts at most one source; arriving work
gets priority before the next turn. Both automation pause and history pause block
preparation, and manual requests retain priority on the shared worker. There is
no second worker or additional CPU concurrency. A worker restart defers rebuilding
the head to idle time again. Optional preparation failure drops that request;
a later eligible query may request preparation again. The snapshot includes at
most eight targets, 128 selected labelled sources, and 256
total sources including references (at most 512 MiB of source snapshots).
Oversized rosters or references without a
usable current PDQ fingerprint fall back to native. Models stay in the worker;
restart rebuilds them from cached features when idle. Warm-up does not automatically requeue
already completed images; the existing explicit historical-refresh action remains
the way to reconsider them. No new background history sweep is introduced.

S36 uses B36's boxes without a second detector, two CPU threads, and an independent
atomic feature-cache namespace. Once ready, query extraction is skipped unless an
enabled, ready, not-already-accepted target exists. Missing query PDQ is computed
from the captured immutable source outside the database lock, in memory only;
stored low-quality PDQ is still rejected. Training/reference sources still require
stored usable PDQ. Exact and near-duplicate training/calibration exposures are
withheld. Native code accepts only `recall-tp-minus-2fp-v1` policy responses and
validates their calibration counts, error budget, utility and threshold. Before publication,
native code rechecks the training snapshot, source-file identities, query,
references, scope and manual decisions. Optional failure or stale training drops
only additions; source/scope changes invalidating native evidence still cancel the
whole transaction. Added judgments retain model/snapshot/gate/region provenance
under `prediction.augmentation`; files and saved folders are not moved.

Code and fixture checks do not constitute Windows/Tauri-window acceptance or a
production-quality measurement. Historical recall-calibration gains belong to
their recorded experimental inputs, not automatically to a newly built live head.

## Frozen contract

`baseline.json` pins the models, hashes, threshold, preprocessing and crop policy.
Both references and queries use cropped features; only no-valid-crop cases use
the whole image. Every query crop must match at least two distinct reference
images, using the best crop per reference. There is no whole-image OR branch.
Exactly five distinct content hashes are required; similarity-based duplicate
rejection is not part of this baseline. GIF decoding uses frame zero, as in the
experiment; this does not adopt animated-media scanning for the product.

The metric graph runs on one query plus five reference groups, at most 48
vectors and a 48x48 float32 output (9,216 bytes). This bounds the distance matrix,
not the decoder/model's total process memory. Image dimension/resource limits,
cache lifecycle and cancellation are handled by the Batch 3 wrapper below.
Interpreter packaging and Linux/WebView acceptance remain later gates.

## Batch 1 plan and gate

1. Preserve the original experiment and reports. Pin the test_3 reference names
   recorded by `verification-generic-check.json`; compare its score rows with the
   original fixed report before using it as provenance.
2. Extract the frozen inference algorithm into `runtime.py`; keep model sessions
   alive across JSON-lines requests in `worker.py`.
3. Test preprocessing against the original implementation, same-crop/distinct-ref
   consensus, threshold boundaries, fallback, hash rejection and bounded metric parity.
4. `verify.py` cold-runs Hina and test_3 through the subprocess worker, compares
   every consensus distance/pass with saved reports at absolute tolerance 1e-6,
   records input/reference/model/source hashes, checks source immutability and
   confirms a missing query file does not prevent later results. Failure exits nonzero.
5. Write the measured result to the research evidence document. Do not move to
   Registry/migration until this gate has been reported.

Run from `C:\chatgpt` with the already installed environment:

```powershell
& TEST_kisaki/_experiment/.venv/Scripts/python.exe -B -m unittest discover -s _tools/app/character-runtime -p 'test_*.py' -v
& TEST_kisaki/_experiment/.venv/Scripts/python.exe -B _tools/app/character-runtime/verify.py --output .acceptance/character-batch1/report.json
```

The verification output is local evidence, not durable user state. `verify.py`
may read experiment caches only for a separate bounded-metric parity check;
worker inference is cold and has no cache reader. No active-library paths are
included in the dataset requests. Existing report labels remain unchanged.

## Batch 3 native scan

`feature_cache.py` stores disposable `.npz` image features under
`.cache/characters/<extraction fingerprint>/`. Extraction identity includes the
detector/feature-model hashes, preprocessing/crop policy, extraction code AST,
Python, NumPy, ONNX Runtime and Pillow versions. Matching thresholds, comparison
code, learned examples, the worker protocol and cache implementation do not invalidate
features. Runtime/result identity remains separate and tracks all worker/comparison
sources, so changed decisions are recomputed while image features remain reusable.

Reads still verify source bytes and cached content/shape/finiteness. Corrupt entries
are recomputed; writes are atomic. Machine-local `cache-compatibility.json` beside
the models can map an extraction identity to explicitly verified legacy namespaces.
Only exact 64-character hashes are accepted, at most eight namespaces; unknown caches
are never inferred compatible. Legacy entries are read through the same validation
without copying or rewriting them. Old namespaces have no automatic eviction.

The legacy manual scan path remains target/series scoped. The native automatic owner
uses the shared scope resolver: a registered series owns its ordinary descendants;
when no registered ancestor exists, ready characters in eligible descendant series
are compared together. Unrelated folders and Originals do not enqueue character work,
and explicit reference
assets are excluded from authorizing themselves. One worker runs per Library. Native state holds the latest scan per target, including pending, unmatched,
recommended, error and stale rows, with pages of at most 200. Restarting discards
these recomputable rows; feature files and durable human decisions remain separate.

The runtime does not download models or install Python. Persistent runtime/system
failure exposes the quiet `분석 환경 설정` recovery action, which provides a native
picker for an existing Python executable and model folder. It probes the real worker
and validates the frozen model baseline before atomically saving
`character-runtime.json` in the app configuration directory. Cancelling either picker
leaves the previous error/settings state intact.
A failed probe leaves previous settings intact. Settings are machine-specific,
outside library metadata recovery. Alternatively, explicit host overrides are:

```powershell
$env:LAKOMICS_CHARACTER_PYTHON = 'D:/configured-runtime/python.exe'
$env:LAKOMICS_CHARACTER_MODELS = 'D:/configured-models'
```

The executable must provide the dependencies used by the frozen runtime. Model
hashes are checked at every worker startup. Script resources are declared in Tauri
configuration; development uses the source directory. Renderer IPC takes IDs and
fingerprints, never executable/model/image paths. No HTTP scan endpoint is added.

The private scan protocol emits `ready`, accepts one `prepare` with 5–25 path/hash
entries, then one `query` at a time. The native owner must keep stdin open; EOF is
ownership loss and terminates the worker even during inference. Rust kills/reaps
on cancellation, protocol failure, timeout or normal completion; stdout messages
are bounded to 256 KiB and each response has a 120-second deadline. Images over
256 MiB or 50 million pixels are rejected rather than changing preprocessing.

Test from `_tools/app/src-tauri` with an explicitly supplied existing Python environment:

```powershell
$env:LAKOMICS_CHARACTER_TEST_PYTHON = 'C:/chatgpt/TEST_kisaki/_experiment/.venv/Scripts/python.exe'
cargo test --lib library::character -- --include-ignored --nocapture
```

The opt-in Rust tests use TEMP copies and the existing experiment models. They do
not open the active library. This proves the Rust-to-subprocess path, not WebView
IPC, bundled-interpreter installation or large-library performance acceptance.

## Quiet automation, correction, and durable judgments

Routine collection does not expose a Character Review inbox, per-character pending
badges, scheduler counts, cache state, or target-by-target progress. Automatic work
runs quietly for the nearest registered series, or eligible descendant series of an
ordinary parent folder, and uses the current explicit reference set. Character management keeps visible correction/recovery actions without
turning unresolved history into a required review queue.

Reference growth affects newly enqueued images immediately. Historical reconsideration
starts only from the explicit `과거 미분류 이미지 갱신` action, runs below fresh work,
and is durable across restarts. Its pause flag is separate from the normal automatic
worker, so pausing historical maintenance does not block new-image classification.

Recommendation approvals carry scan, target and runtime fingerprints. Native code
rechecks actual reference/query bytes and scope before a single transaction stores
human decisions; multiple character approvals roll back together. Explicit manual
assignment remains separate. Automatic finalization adds character memberships but
never changes the saved ordinary classification or the source file. Cross-series
competitors participate in the same arbitration; existing manual decisions remain
authoritative. Decision history, automatic evidence,
predictions, and confirmed relations are durable; the machine-local feature cache remains
disposable and can be rebuilt after restart.

For analysis-bound decisions, `reference_snapshot` stores an object containing
`scanId`, `runtimeFingerprint`, `prediction` and `references`; manual decisions keep
the reference array. The legacy field name `baseline_fingerprint` stores the full
runtime fingerprint for analysis-bound decisions, including the frozen baseline.
Later character workflow migrations persist automatic queue evidence, explicit supporting references,
series exclusions, manual-only characters, groups, and protected classification roles.

## Explicit supporting references

The five manually selected anchors remain required. A user may explicitly add up to
20 additional distinct-content images already assigned to that character. Ordinary
manual accept/reject/clear decisions never mutate this set. Supporting references must
remain normal still images in the character's series scope; invalid references stay
visible for recovery and suspend automatic arbitration for that series until fixed.
These are retrieval examples, not model weight training. References actually used for
a query are recorded and their current content/scope is revalidated before publication.

`learned_compare.py` compares those examples through the unchanged five-reference
metric in bounded groups, discards padding votes, then computes same-crop distinct-image
consensus over the combined pool. Recommendation remains two matches. Automatic
approval requires same-crop support from **six distinct references**, with the sixth-smallest
reference distance at or below **0.16**, resolved same-person competition, and no whole
fallback (`AUTOMATIC_REFERENCE_SUPPORT = 6`). Two automatic-strength candidates for
an overlapping person always remain unresolved. A recommendation-only competitor
(two or more votes) stops blocking only when its second-smallest distance is at least
**0.05 greater** than the winner's sixth-smallest distance, on every overlapping crop.
Missing, failed, fallback, or malformed competing evidence cannot authorize this
relaxation. Different people are still classified independently; manual decisions
and self-reference exclusions remain authoritative. These distances are not
probabilities, and the margin is a conservative policy choice, not a calibrated
accuracy guarantee. The offline evaluator records this as policy version 2 and
retains version 1 replay for frozen datasets. No historical work is automatically
requeued by this policy change.

Characters with only the five anchors can still be
recommended but cannot satisfy automatic approval until additional explicit supporting
references exist. The recommendation threshold remains unchanged. The UI displays the
actual reference count. Worker preparation accepts 5–25 images.

Manual scan buttons now apply the same automatic policy when the selected series has
automatic classification enabled. They compare all ready characters in that series
before applying, so a single selected-character scan cannot bypass ambiguity checks.

### Common-person reference regions

The product resolves reference regions before comparing queries. Existing manual
regions take precedence; single-person detections need no confirmation. For an
unselected multi-person image, a common person can be inferred from a matching
triangle containing an existing manual/single-person anchor and two other source
images. Subsequent synchronous rounds require agreement from two selected source
images. Each image contributes at most one vote, ties abstain, and query images
never help choose reference regions. Without an anchor, no identity is guessed.

Inferred choices are transient (`state: automatic`, `automaticIndex`), not saved
manual selections. Evidence retains the original `referenceSelections` alongside
the resolved `referenceRegions` and `referenceStatuses`. Stale manual bindings and
images with no detected person supply no votes. Metric calls remain bounded to
48 vectors, and prepared views are reused across queries. Incremental comparison
falls back to full-set preparation when an old or added reference could change
common-person inference; stable explicit/single/no-region views retain delta reuse.

Character settings inspect references quietly. A manual chooser is offered only
when fewer than six usable references remain and an unresolved region can help;
it opens on request and stops once reinspection reaches six. Optional correction
remains available. Six usable references are not a classification guarantee:
query support, the stricter automatic distance gate, and competitor arbitration
still apply. This change does not start historical reanalysis.

### First-analysis timing (opt-in)

Set `LAKOMICS_CHARACTER_PROFILE=1` before launching the normal Tauri development
command to write cumulative JSON `characterProfile` records to the development
terminal. The default remains quiet. Windows PowerShell uses
`$env:LAKOMICS_CHARACTER_PROFILE='1'`; Linux uses
`LAKOMICS_CHARACTER_PROFILE=1 npm run tauri -- dev` from `_tools/app/`.
Do not start a production-library scan without the user's approval.

Counters separate file hashing, image decode, detector inference, feature inference,
metric inference, total comparison and total cache extraction. Total counters contain
substage time; do not sum totals and their substages. Compare per-operation deltas,
cache hits and extraction counts, not cumulative time alone. Native manual scans also
report `native_input_verification_ms` for source preparation. No file paths, asset
names or image content are included in timing records.

Instrumentation leaves the frozen inference implementation, CPU settings, feature
cache identity and source-integrity checks intact. Cold/warm synthetic measurements
validate the instrumentation and cache reuse; they do not establish real-library
throughput or justify a CPU/GPU configuration change.


## Frozen offline evaluation

See [HOLDOUT.md](HOLDOUT.md) for the standard-library-only exporter and evaluator.
It freezes explicit manual labels and pre-feedback evidence, screens duplicate and
reference leakage, and reports automatic/recommendation metrics without inference.

## S36 primary-model preparation (stage 2a, code only)

### Verify feature equivalence after moving PCs or upgrading Python

Python build details are part of the computed B36/S36 fingerprints. Before reusing
old features on another PC or Python build, run the installed runtime Python with
`-B` from this directory (close the worker before verification):

```text
python -B feature_equivalence.py --library /fixture/library --models /existing/models --sample 60 --kind both
python -B feature_equivalence.py --library /fixture/library --models /existing/models --sample 60 --kind both --write
```

The default is a dry-run that still recomputes a random sample of 60 cached images
per kind. S36 always checks the namespace pinned by `s36_policy.json`. B36 selects
the namespace containing the most recently written `.npz` entry; use
`--from <full-old-b36-id>` to select it explicitly (also with `--kind both`).
`--kind s36` and `--kind b36` verify only that kind. Sources are resolved through
`library.sqlite` opened with `mode=ro`, restricted to normal image assets.
Entries without a matching normal image in the DB are excluded before sampling
and counted as `skipped_unresolvable`, not mismatches. If fewer than the requested
number remain, all are checked; at least 20 resolvable entries per kind are required,
and `--sample` must be at least 20.

Every sampled source must be available and hash-valid; recomputed boxes, fallback
and vectors must match exactly (`max_diff == 0`). Too few entries, corrupt caches,
missing sources or any mismatch refuse receipt writes. JSON output includes the
computed/old IDs, resolvable-entry and skipped counts, actual sample size,
mismatches, maximum difference and errors. Exit 0
means verification succeeded; failure returns 1. Sampling is evidence for those
images, not a proof for every possible image.

Only `--write`, after every requested kind passes, merges receipts in the models
directory, replacing each file atomically. S36 uses `s36-compatibility.json`
(`{"<computed-id>": "<pinned-id>"}`); B36 uses the existing
`cache-compatibility.json` (`{"<computed-id>": ["<old-id>"]}`). Malformed existing
receipts are never overwritten. The models directory must be outside the library.
The tool never writes the library, database or feature caches. Restart the worker
after writing. S36 uses the pinned identity and namespace only for an exact local
receipt match; missing/malformed receipts retain the computed identity. Fingerprint
computation, policy and thresholds are unchanged. Rerun verification after the
runtime changes; do not copy another machine's receipt as verification.

The current desktop scanner uses S36. `baseline.json` and manual region
bindings are unchanged. S36 `feature_id` now hashes only the encoder's contract,
image validation, session setup, detector crop selection and extraction AST,
plus pinned S36 weights and the baseline extraction identity (including Python,
NumPy, Pillow and ONNX Runtime versions). Comments, cache I/O and unrelated
functions no longer expire vectors. This is a one-time namespace change from the
old whole-file identity; no old cache is migrated, copied or declared compatible.
S36 writes use unique same-directory `.part` files and atomic replacement.
Startup cleanup preserves live POSIX writers; legacy/unidentified partials have
24 hours of grace (also used on Windows, where no process signal is sent).

`s36_scoring.py` is the NumPy-only shared CCIP cosine/knn3/contrast implementation,
with per-crop scores and the native same-person overlap test. Replay calls that
implementation with already normalized float32 vectors, preserving its numerical
results. Raw-vector callers normalize through the default scoring entry point.
No primary-model activation or native publication integration is included here.

`s36_library_cache.py` prepares only
`.cache/characters/s36-augmentation-v1/<feature_id>/<hash>.npz`. It accepts a
read-only replay export, or `--hashes` with a JSON list of objects containing
`content_hash` and `media_kind`. It verifies canonical source bytes, reads existing
B36 boxes without constructing a cache writer, and otherwise runs the current
B36 detector policy through the encoder/runtime helpers. It skips non-images and
whole-image fallbacks, uses at most two ONNX intra-op threads (one inter-op), and
resumes from validated S36 entries. It never opens a library database.

**Dry-run first. A real run needs explicit user approval because it writes the
library `.cache`.** Use the installed runtime Python with `-B`; supply actual
paths and the dry-run's exact `feature_id` for an approved write:

```text
python -B s36_library_cache.py --dataset /research/replay.json --library /fixture/library --models /existing/models --cpu-minutes 5 --stop /research/STOP --limit 10 --dry-run
python -B s36_library_cache.py --dataset /research/replay.json --library /fixture/library --models /existing/models --cpu-minutes 5 --stop /research/STOP --limit 10 --expect-namespace <feature_id>
```

Dry-run prints JSON counts and an explicitly assumed CPU planning range without
loading ONNX sessions, creating directories or cleaning partials. Detection may
later discover additional fallbacks. The CLI disables ORT telemetry before import
to prevent telemetry files or uploads. `--limit` bounds uncached image attempts;
validated hits do not consume it. STOP and CPU time are checked between blocking
operations; one in-flight decode/hash/model call can exceed the budget, after
which no further extraction or publication occurs. The CPU budget is per run,
including all process threads; resume gets a new budget, with no ledger writes.
Full-library extraction, calibration, in-app shadow and publication are later,
separately authorized stages.

## S36 full-library features and calibration (stages 2b–2c, 2026-09-23)

The approved full-library extraction wrote 8,282 new entries (126 already cached;
436 non-images and 117 whole-image fallbacks skipped) into namespace
`e4be203d…ba9f`. Chronological replay of that namespace chose knn3 (AUC 0.80).
`s36_policy.json` pins the resulting shadow policy: automatic membership at knn3
≤ 0.1304 (walk-forward target 2%) only after at least 100 earlier manual
rejections, and recommendations up to 0.1490 (target 5%). From 2026-09-10 this
replays at 39.5% recall / 0.81% FPR automatic and 48.5% / 1.89% recommended. The
first replay day is excluded by the rejection guard: with 25 rejections its
threshold admitted 16–17 false positives for one character. The pinned file now
supplies the optional stage 2d shadow observer described below. `baseline.json` is unchanged; publication (stage 3) remains a separately
authorized stage. The policy file's retained status text describes its
calibration-time state.

Revision `s36-knn3-v2` (2026-09-23): the prospective review of backfilled new findings
found automatic ≤ 0.1304 only 28/39 correct and recommendations ≤ 0.1490 only 6/30
accepted, while automatic ≤ 0.1085 was 19/19 and ≤ 0.12 was 22/26. The shadow policy
now uses automatic ≤ 0.1085 (the replay's 0.5% target) and recommendations ≤ 0.12;
the previous values are kept under `revision.previous` in the policy file.


## S36 shadow scoring (stage 2d)

The S36 scoring switch controls personal scoring and the associated automatic
placements. Turning it off leaves reference inspection available and does not
reactivate the old classifier. The model defaults to the configured
`augmentation/model_feat.onnx`.
Missing/malformed `s36_policy.json` or a runtime `feature_id` mismatch refuses
shadow scoring, with no policy fallback.

When S36 is enabled, each completed incremental query with an evaluated roster
stores its outcomes in `character_shadow_jobs` in the same library transaction
as its native predictions. One owner handles due images in order. Native jobs,
history refresh and augmentation warm-up have priority. Power saving, pause,
preemption and restart leave the job pending. Replacing or cancelling the parent
generation invalidates its job. The owner removes a job in the transaction that
publishes its S36 result, including a valid no-match. A cache write on its own
never completes a job. Failed jobs stay visible in the activity count and retry
after 5, 30, 120 and 600 seconds, then every 30 minutes. No automatic acceptance
thresholds or manual decision protections change.

Only the query can extract S36 features, reusing validated native crop geometry
and `.cache/characters/s36-augmentation-v1/<feature_id>/<hash>.npz`. Non-images,
missing geometry and whole-image fallbacks abstain. Gallery features are validated
cache reads, never backfilled. The calibration's resolved references, chronological
manual witnesses (one vote per image), same-post / transitive whole-image PDQ ≤31
exclusions and shared knn3 scorer are reused. Feedback becomes available immediately
after its timestamp, without offline replay's one-day lag. Automatic memberships
are not positives; empty galleries abstain. The automatic guard counts prior
library-wide manual rejection events at the scoring snapshot.

Shadow writes only `.cache/characters/s36_shadow.sqlite`, table `scores`, upserting
by `(asset_id, target_id, policy_version)`. Columns are `asset_id`, `content_hash`,
`target_id`, nullable `knn3`, `verdict` (`automatic`, `recommended`, `none`,
`abstain`), `policy_version`, `feature_id`, `native_outcome`, `native_at`,
`scored_at`, `prior_manual_rejections`, and `origin` (`live` / `backfill`). Native outcomes distinguish
`accepted_automatic`, `accepted_manual`, `rejected_manual`, `cleared_manual`,
`recommended` and `none`. Native observation and scoring times are separate.
No native decision reads this disposable cache.

Settings → Advanced → Character recognition status → **기존 이미지도 준비**
explicitly queues historical scoring on the same idle worker, in roster batches
of at most 32 images. It reuses S36 query features when present; a missing query
feature now uses the live GPU-capable extractor with an immutable source snapshot
and the pinned detector. Whole-image fallbacks still abstain, and galleries are never extracted by this operation. It preserves manual
pair decisions, series/target opt-outs, pause, saver mode and cancellation. Progress
appears in the settings row and the existing activity list. This only prepares
scores without publishing automatic memberships. The separate legacy repair pass
checks up to 500 completed jobs from the last 14 days for missing scores. Neither
limit applies to pending jobs from the durable queue.

The report CLI reads only this cache and an existing `replay_dataset.py export`
JSON, never the library DB. It prints JSON and optionally creates an output outside
the library, rejecting overwrites and symlink escapes:

```text
python -B s36_shadow_report.py --cache /fixture/library/.cache/characters/s36_shadow.sqlite --dataset /research/replay.json --output /research/shadow-report.json
```

Reports separate policy/feature versions, count later manual accept/reject/unknown
labels per verdict, and show automatic precision, recommendation acceptance rate
and native outcome cross-tabs/agreement. Truth is the latest strictly later manual
judgment of the same asset/hash/target; clears and changed/unavailable assets are
unknown. Rates use reviewed rows only, not all arrivals. Verification uses fixtures;
real-library native runtime, actual model inference and Windows remain unverified.

## S36 publication per character (stage 3)

For a mapped character, automatic placement requires an automatic S36
verdict plus a PixAI reading of at least 0.85 for a linked name. The live
worker rechecks identity, coverage, scope and previous decisions. It selects
one winner per person. Applying tagger review also reconciles late PixAI
readings against current cached automatic verdicts. Unmapped characters can
use S36 alone once their existing learning criteria are met. Disabling S36
scoring suppresses live placement. Earlier user decisions take precedence.

`학습 인식이 넣은 것 되돌리기` (설정 › 고급 › 캐릭터 인식 상태) clears a series' S36-made
acceptances that nobody has judged since, through the ordinary manual decision path. The
review screen adds a `기존 자동 분류 점검` tab listing automatic acceptances whose S36
score does not support them (shadow verdict `recommended`/`none`).

An older `character-runtime.json` may still hold `s36_series` / `s36_excluded_targets`
from the former per-series switch; they are ignored. The read-only readiness line per
character (judged, wrong, allowed, examples, `learning` / `collecting` / `hold`) is
shown on the character cards and in 설정 › 고급.

## Optional Windows GPU extraction

The native worker requests `--gpu` only on Windows with the active `main`
performance profile and unrestricted workload. Linux, the laptop profile, and
restricted/light mode keep CPU sessions and the existing thread budgets. A
workload-mode change recreates the resident worker on its next use through the
existing configuration comparison; changing the performance profile still requires
the application's normal restart. DirectML is used only when the selected Python
environment exposes `DmlExecutionProvider`. Session initialization failures fall
back to the original CPU constructors, with one diagnostic line on stderr.

GPU constructors live in `gpu_providers.py`; the frozen CPU extraction source and
CPU feature identities are unchanged. Pick the existing GPU environment's Python
through character runtime setup (the `python` setting in `character-runtime.json`
under the application config directory; `LAKOMICS_CHARACTER_PYTHON` overrides it).
A different ONNX Runtime version still produces a different feature namespace.
Before reusing CPU caches in that environment, run `feature_equivalence.py` with
the GPU Python and `--gpu --kind both --write`, supplying the configured `--library`
and `--models` paths. It uses the same GPU constructors as the live worker and
writes only machine-local `cache-compatibility.json` and `s36-compatibility.json`
receipts when every requested check passes. The existing exact feature comparison
is preserved: even small vector differences refuse a receipt. Neither cache files
nor the library database are rewritten by this check.
The `--gpu` equivalence check also refuses a receipt if any session fell back to
CPU, since that would not verify GPU-produced features.

## S36 review screen (stage 4, early)

Series view → `S36 확인` opens a fullscreen review of shadow rows scored
`automatic` or `recommended` under the newest policy version, one image at a
time with the candidate character's references. `맞음`/`아님` are ordinary
manual decisions through `record_character_decisions` (undo clears the same
pair); the shadow cache is only read, never written, and shadow rows remain
non-evidence. The header shows the automatic tier's running precision and the
recommendation acceptance rate from manual decisions made after scoring, which
is the evidence stage 3 waits for. Pairs already decided, stale hashes, missing
or disabled characters and non-image assets are excluded; a missing cache is an
empty list.

`기존 이미지 채점` explicitly scores historical normal images using validated S36
cache entries only: no extraction or detection. It uses the native scope/ready,
enabled, non-manual-only roster and excludes currently accepted/rejected manual
pairs (clears are eligible). Missing, corrupt and whole-image fallback entries
are skipped. One cancellable job groups candidates by their series target roster
(including manual pair exclusions), with at most 32 images per native idle turn,
below native jobs, reference refresh, augmentation and live shadow work. Each
batch writes one metadata snapshot, loads gallery features once, and replays
manual decisions once at the job's fixed scoring time. Query duplicate groups
are excluded individually; exclusion of a reference group still resolves the
remaining references so automatic multi-person choices stay identical. Normal
stop, pause, worker deadlines and CPU/thread limits apply, with cancellation
checks between queries. Completed/skipped progress counts images, not pairs;
native preemption retries only the unpublished remainder, while explicit cancel
discards it.

The resident worker retains at most 8,192 gallery entries / 128 MiB of vectors,
keyed by cache root, feature identity and content hash. File identity, size and
nanosecond modification/change timestamps invalidate replaced/removed features;
missing entries are also rechecked. Every new snapshot replays current labels
and reference selections; image metadata invalidates the existing group cache.
The live single-query scoring path is unchanged.
Scoring reuses the live gallery/witness/knn3 policy and the rejection guard at its
snapshot. Both paths already exclude the query's transitive same-post/PDQ ≤31
group, including uncached bridges; the worker reuses one metadata-keyed group map
until metadata changes. Backfill writes only the disposable shadow database;
legacy rows upgrade to `origin=live`, unknown schemas are refused, and backfill
cannot replace a live row scored at the same or a later time.

Review keeps automatic before recommended, with stable SHA-256 ordering of
`policy_version|asset_id|target_id` inside each tier. The summary retains overall
`automatic`/`recommended` counts and adds `byOrigin.live`/`byOrigin.backfill`, each
with both tiers' pending/accepted/rejected counts. The screen shows separate
origin precision, progress and cancellation, and refreshes when the job finishes.
