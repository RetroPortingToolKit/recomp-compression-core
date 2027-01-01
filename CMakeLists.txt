cmake_minimum_required(VERSION 3.20)
project(recomp_compression_core LANGUAGES C)
find_package(Python3 3.9 REQUIRED COMPONENTS Interpreter)

set(_out "${CMAKE_CURRENT_BINARY_DIR}/native")
set(_name "${CMAKE_SHARED_LIBRARY_PREFIX}recomp_compression_core${CMAKE_SHARED_LIBRARY_SUFFIX}")
if(WIN32)
  set(_name recomp_compression_core.dll)
endif()
set(_args)
set(_outputs "${_out}/${_name}")
if(WIN32)
  if(MINGW)
    list(APPEND _args --mingw)
    set(_import "${_out}/librecomp_compression_core.dll.a")
  else()
    set(_import "${_out}/recomp_compression_core.dll.lib")
  endif()
  list(APPEND _outputs "${_import}")
elseif(APPLE)
  foreach(_arch IN LISTS CMAKE_OSX_ARCHITECTURES)
    list(APPEND _args --apple-arch "${_arch}")
  endforeach()
endif()

option(RECOMP_COMPRESSION_BUILD_STATIC "Expose the native static library" OFF)
if(NINTENDO_SWITCH AND RECOMP_COMPRESSION_BUILD_STATIC)
  # Use the freestanding ARM64 target. libnx/newlib supplies the C runtime
  # when the consumer links the final NRO with devkitA64.
  find_program(_cargo cargo REQUIRED)
  set(_cargo_dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
  set(_archive "${_cargo_dir}/aarch64-unknown-none/release/librecomp_compression_core.a")
  add_custom_command(OUTPUT "${_archive}"
    COMMAND "${_cargo}" rustc --release --locked --lib --crate-type staticlib
            --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
            --target-dir "${_cargo_dir}" --target aarch64-unknown-none
            # Re-emit alloc and core as PIC too. The distributed bare-metal
            # libraries use absolute pointers in read-only sections.
            -- -C panic=abort -C relocation-model=pic -C embed-bitcode=yes -C lto=fat -C codegen-units=1
    DEPENDS CMakeLists.txt Cargo.toml Cargo.lock src/lib.rs src/vpk.rs src/streams.rs src/ffi.rs src/switch.rs
    VERBATIM)
  add_custom_target(recomp_compression_build DEPENDS "${_archive}")
  add_library(recomp-compression::static STATIC IMPORTED GLOBAL)
  set_target_properties(recomp-compression::static PROPERTIES
    IMPORTED_LOCATION "${_archive}"
    INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/include")
  add_dependencies(recomp-compression::static recomp_compression_build)
  return()
endif()
if(ANDROID AND RECOMP_COMPRESSION_BUILD_STATIC)
  # The Android linker belongs to the game build. Never link a host Rust
  # archive or require a host-loadable DLL for the target ABI.
  if(ANDROID_ABI STREQUAL "arm64-v8a")
    set(_rust_target aarch64-linux-android)
  elseif(ANDROID_ABI STREQUAL "armeabi-v7a")
    set(_rust_target armv7-linux-androideabi)
  elseif(ANDROID_ABI STREQUAL "x86_64")
    set(_rust_target x86_64-linux-android)
  elseif(ANDROID_ABI STREQUAL "x86")
    set(_rust_target i686-linux-android)
  else()
    message(FATAL_ERROR "Unsupported Android ABI ${ANDROID_ABI}")
  endif()
  find_program(_cargo cargo REQUIRED)
  set(_cargo_dir "${CMAKE_CURRENT_BINARY_DIR}/cargo")
  set(_archive "${_cargo_dir}/${_rust_target}/release/librecomp_compression_core.a")
  add_custom_command(OUTPUT "${_archive}"
    COMMAND "${_cargo}" rustc --release --locked --lib --crate-type staticlib
            --manifest-path "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
            --target-dir "${_cargo_dir}" --target "${_rust_target}"
    DEPENDS Cargo.toml Cargo.lock src/lib.rs src/vpk.rs src/streams.rs src/ffi.rs VERBATIM)
  add_custom_target(recomp_compression_build DEPENDS "${_archive}")
  add_library(recomp-compression::static STATIC IMPORTED GLOBAL)
  set_target_properties(recomp-compression::static PROPERTIES
    IMPORTED_LOCATION "${_archive}"
    INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/include")
  target_link_libraries(recomp-compression::static INTERFACE dl log m)
  add_dependencies(recomp-compression::static recomp_compression_build)
  return()
endif()
if(RECOMP_COMPRESSION_BUILD_STATIC)
  set(_archive "${_out}/${CMAKE_STATIC_LIBRARY_PREFIX}recomp_compression_core${CMAKE_STATIC_LIBRARY_SUFFIX}")
  list(APPEND _args --static)
  list(APPEND _outputs "${_archive}")
endif()

add_custom_command(OUTPUT ${_outputs}
  COMMAND "${Python3_EXECUTABLE}" -B "${CMAKE_CURRENT_SOURCE_DIR}/tools/build_decoder.py"
          --target-dir "${CMAKE_CURRENT_BINARY_DIR}/cargo" --native-dir "${_out}" ${_args}
  DEPENDS Cargo.toml Cargo.lock src/lib.rs src/vpk.rs src/streams.rs src/ffi.rs
          tools/build_decoder.py tools/stage_python.py
  VERBATIM)
add_custom_target(recomp_compression_build DEPENDS ${_outputs})
add_library(recomp-compression::core SHARED IMPORTED GLOBAL)
set_target_properties(recomp-compression::core PROPERTIES
  IMPORTED_LOCATION "${_out}/${_name}"
  INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/include")
if(WIN32)
  set_property(TARGET recomp-compression::core PROPERTY IMPORTED_IMPLIB "${_import}")
elseif(NOT APPLE)
  set_property(TARGET recomp-compression::core PROPERTY IMPORTED_NO_SONAME TRUE)
endif()
add_dependencies(recomp-compression::core recomp_compression_build)

if(RECOMP_COMPRESSION_BUILD_STATIC)
  add_library(recomp-compression::static STATIC IMPORTED GLOBAL)
  set_target_properties(recomp-compression::static PROPERTIES
    IMPORTED_LOCATION "${_archive}"
    INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/include")
  add_dependencies(recomp-compression::static recomp_compression_build)
  if(WIN32)
    target_link_libraries(recomp-compression::static INTERFACE
      kernel32 ntdll userenv ws2_32 dbghelp synchronization)
  else()
    find_package(Threads REQUIRED)
    target_link_libraries(recomp-compression::static INTERFACE Threads::Threads ${CMAKE_DL_LIBS} m)
    if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
      target_link_libraries(recomp-compression::static INTERFACE rt util)
    endif()
  endif()
endif()
