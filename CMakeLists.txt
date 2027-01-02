cmake_minimum_required(VERSION 3.18)
project(sps_forge VERSION 1.1.0 LANGUAGES CXX C)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Vendored verify-only subset of orlp/ed25519 (zlib license, see cpp/third_party/ed25519/).
# Lets the C++ host verify Ed25519-signed update notices natively and automatically, without
# depending on the separate, currently-unlinked Rust core (see the SPS_FORGE_LINK_RUST option
# below — it only adds a compile definition, it never actually links the Rust staticlib, so
# nothing should depend on it being present until that's wired up properly).
set(SPS_FORGE_ED25519_SOURCES
  cpp/third_party/ed25519/verify.c
  cpp/third_party/ed25519/sha512.c
  cpp/third_party/ed25519/ge.c
  cpp/third_party/ed25519/fe.c
  cpp/third_party/ed25519/sc.c
)

add_executable(sps_forge cpp/src/main.cpp ${SPS_FORGE_ED25519_SOURCES})
target_include_directories(sps_forge PRIVATE cpp/src cpp/third_party/ed25519)
set_source_files_properties(${SPS_FORGE_ED25519_SOURCES} PROPERTIES LANGUAGE C)

if(WIN32)
  target_link_libraries(sps_forge PRIVATE ws2_32 shell32 user32)
  target_compile_definitions(sps_forge PRIVATE _WIN32_WINNT=0x0A00 WIN32_LEAN_AND_MEAN NOMINMAX)
elseif(APPLE)
  find_library(COREFOUNDATION_LIB CoreFoundation)
  target_link_libraries(sps_forge PRIVATE pthread ${COREFOUNDATION_LIB})
else()
  target_link_libraries(sps_forge PRIVATE pthread)
endif()

# Optional linkage with prebuilt Rust staticlib (libsps_forge_core.a / sps_forge_core.lib)
option(SPS_FORGE_LINK_RUST "Link Rust sps_forge_core static library" OFF)
if(SPS_FORGE_LINK_RUST)
  target_compile_definitions(sps_forge PRIVATE SPS_FORGE_HAS_RUST=1)
endif()

# Optional linkage with prebuilt Zig guard staticlib
option(SPS_FORGE_LINK_ZIG "Link Zig forge_guard static library" OFF)
if(SPS_FORGE_LINK_ZIG)
  target_compile_definitions(sps_forge PRIVATE SPS_FORGE_HAS_ZIG=1)
endif()

install(TARGETS sps_forge RUNTIME DESTINATION bin)
install(DIRECTORY ui/ DESTINATION bin/ui)
install(DIRECTORY skills/ DESTINATION bin/skills)
install(DIRECTORY tools/ DESTINATION bin/tools)
# Ships the public verification key next to the binary so automatic update-signature
# verification (see verify_update_signature_native in cpp/src/main.cpp) works out of the box —
# it's the public half of the keypair only, safe to ship.
install(FILES rust/sps_forge_core/update_pubkey.txt DESTINATION bin)
