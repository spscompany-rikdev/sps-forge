cmake_minimum_required(VERSION 3.18)
project(sps_forge VERSION 1.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_executable(sps_forge cpp/src/main.cpp)
target_include_directories(sps_forge PRIVATE cpp/src)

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
