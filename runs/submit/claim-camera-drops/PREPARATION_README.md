Prepared locally; not submitted. Supersedes ../prepared/ for upload.

S6 -> S7: >=10 queue drops and 0 < offered load <=70% in >=20 observed adjacent-second intervals within snapshots 2..32. Missing snapshots and late callbacks are allowed; actual elapsed time determines load. Gaps and intervals with counter resets or changed metadata are skipped.

6/6 simulator cases, 5 native tests, 3 detector-WASM missing/late/insufficient-data checks, and 62 full-trace counter checks passed.
REQUIREMENTS.md is the current README. SOURCE.tar.gz preserves dirty-source inputs; BASE_COMMIT alone does not reproduce them.
