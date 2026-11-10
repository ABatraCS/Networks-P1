# Sync late-start: prepared, not submitted

The named switch/detect WASMs match RESULTS.json and passed all recorded checks.
See REQUIREMENTS.md for the exact rule and limitations. No egg win or difficulty is established.
BASE_COMMIT is the checkout base, not a claim that these new files were committed.
SOURCE.tar.gz and SOURCE_SHA256.json preserve actual build inputs and local validation tools.
The source archive includes the working Makefile with pre-existing unrelated targets.
TRUTH.json is retrospective evidence; it is not a compatible full detector truth test.
Rebuild/validate from source with make check-sync-late-start.
