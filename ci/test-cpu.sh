#!/usr/bin/env bash
set -euo pipefail

# The session tests leave their temporary song stores on disk.
test_dir=$(mktemp -d "${TMPDIR:-/tmp}/flash-mlx-tests.XXXXXXXX")
trap 'rm -r -- "$test_dir"' EXIT
export TMPDIR="$test_dir"

# These tests evaluate MLX arrays. Keep the CPU tests in the same modules.
metal_tests=(
  model::lora::tests::a_pair_changes_the_output_the_same_way_beside_and_inside_a_weight
  model::lora::tests::only_a_quantized_weight_gets_the_factor_at_the_precision_of_the_adapter
  model::lora::tests::incomplete_and_damaged_adapters_are_refused
  model::lora::tests::the_identity_covers_weights_configuration_and_strength
  model::weights::tests::a_layer_stays_as_published_unless_bits_are_asked_for
  sampling::tests::truncation_keeps_exactly_top_k_and_breaks_ties_by_id
  sampling::tests::the_nucleus_includes_the_token_that_crosses_top_p
  sampling::tests::the_largest_values_of_a_long_row_come_from_its_groups
  sampling::tests::the_penalty_counts_every_occurrence_inside_the_window
  sampling::tests::a_proposal_the_target_rules_out_is_replaced
  sampling::tests::a_proposal_the_target_shares_is_kept_and_followed
  solver::tests::each_method_computes_the_model_as_often_as_the_official_one
  solver::tests::a_walk_ends_after_the_step_that_is_refused
  solver::tests::each_method_arrives_where_the_official_one_does
)

# Catch stale exclusions before a renamed test can try to use Metal.
library_tests=$(cargo test --locked --lib -- --list)
skip=()
for name in "${metal_tests[@]}"; do
  if ! grep -Fxq "$name: test" <<< "$library_tests"; then
    echo "Missing Metal test: $name" >&2
    exit 1
  fi
  skip+=(--skip "$name")
done

# libtest succeeds even if no tests match. Check each suite independently.
run_tests() {
  local minimum=$1
  shift
  cargo test --locked "$@" | awk -v minimum="$minimum" '
    { print }
    /^test result: ok\./ { passed = $4 }
    END {
      if (passed + 0 < minimum) {
        print "Expected at least " minimum " passing tests" > "/dev/stderr"
        exit 1
      }
    }'
}

run_tests 75 --lib -- --exact "${skip[@]}" --test-threads=2
run_tests 15 --test cli -- --test-threads=2
