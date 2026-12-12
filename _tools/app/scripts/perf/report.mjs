import { baselineDiff } from '../native-check/perf-stats.mjs';
const isCount = value => Number.isInteger(value) && value >= 0;
function validMeasurement(label, row) {
  if (label === 'thumbnail-scroll-back') return isCount(row.mounts) && isCount(row.unversioned);
  if (label === 'home-first-entry' || label === 'home-revisit') {
    if (![row.overviewReads, row.wishlistReads, row.calendarReads, row.revisitReads].every(isCount)) return false;
    if (label === 'home-first-entry') return isCount(row.thumbnails);
    return Number.isFinite(row.shownAtMs) && row.shownAtMs >= 0 && typeof row.sameHome === 'boolean'
      && (row.sameThumbnail === null || typeof row.sameThumbnail === 'boolean');
  }
  return isCount(row.commits) && row.gateway && row.renders && row.invoke;
}

export function parseMeasurements(log) {
  const results = {};
  for (const line of log.replace(/\x1b\[[0-9;]*m/g, '').split('\n')) {
    const match = line.match(/^PERF (.+) (\{.*\})\s*$/);
    if (!match) continue;
    if (Object.hasOwn(results, match[1])) throw new Error(`duplicate measurement: ${match[1]}`);
    const row = JSON.parse(match[2]);
    if (!validMeasurement(match[1], row)) throw new Error(`invalid measurement: ${match[1]}`);
    results[match[1]] = row;
  }
  if (!Object.keys(results).length) throw new Error('No PERF results. Set LAKOMICS_PERF=1 and --silent=false.');
  // Older runs compared two missing image elements and reported a match.
  if (results['home-first-entry']?.thumbnails === 0 && results['home-revisit']) results['home-revisit'].sameThumbnail = null;
  return results;
}
export function compactTable(results) {
  const sum = values => Object.values(values).reduce((a, b) => a + b, 0);
  const table = ['Scenario | commits | probe calls | gateway calls | IPC calls | Profiler ms (diagnostic)'];
  const details = [];
  for (const [label, row] of Object.entries(results)) {
    if (row.commits === undefined) {
      details.push([label, ...Object.entries(row).map(([key, value]) => `${key}=${value ?? 'n/a'}`)].join(' | '));
    } else {
      table.push(`${label} | ${row.commits} | ${sum(row.renders)} | ${sum(row.gateway)} | ${sum(row.invoke)} | ${row.profilerActualMs ?? "n/a"}`);
    }
  }
  return [...table, ...details].join('\n');
}
export function compareResults(results, baseline) {
  // Absent counter keys mean zero calls; absent scenarios mean missing coverage, not a zero-cost win.
  const normalize = (rows, other) => Object.fromEntries(Object.entries(rows).map(([id, row]) => [id, {
    ...row, ...Object.fromEntries(['renders', 'gateway', 'invoke'].map(group => [group,
      Object.fromEntries([...new Set([...Object.keys(row[group] ?? {}), ...Object.keys(other[id]?.[group] ?? {})])].map(key => [key, row[group]?.[key] ?? 0]))]))
  }]));
  return baselineDiff(normalize(results, baseline), normalize(baseline, results));
}
