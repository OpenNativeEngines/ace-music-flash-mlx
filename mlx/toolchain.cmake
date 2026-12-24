# FetchContent keeps the first declaration. Override mlx-c 0.7.0's MLX 0.32.2
# with the runtime's 0.32.5 and restore the two signatures mlx-c calls.
include_guard(GLOBAL)
include(FetchContent)
FetchContent_Declare(
  mlx
  URL https://codeload.github.com/ml-explore/mlx/tar.gz/cfc675e9e59cb6ee29a647cf8fe87ef844eff879
  URL_HASH SHA256=932473c50f96f776b60cb75914840c3e472c412558c3c9cb95c8c6fe87a93c44
  DOWNLOAD_EXTRACT_TIMESTAMP FALSE
  PATCH_COMMAND patch -p1 -f -i "${CMAKE_CURRENT_LIST_DIR}/mlx-c-0.7.0.patch"
)
set(MLX_C_BUILD_EXAMPLES OFF CACHE BOOL "Only build the bindings")
