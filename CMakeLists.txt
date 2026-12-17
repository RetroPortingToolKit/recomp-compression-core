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

add_custom_command(OUTPUT ${_outputs}
  COMMAND "${Python3_EXECUTABLE}" -B "${CMAKE_CURRENT_SOURCE_DIR}/tools/build_decoder.py"
          --target-dir "${CMAKE_CURRENT_BINARY_DIR}/cargo" --native-dir "${_out}" ${_args}
  DEPENDS Cargo.toml Cargo.lock src/lib.rs src/vpk.rs src/ffi.rs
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
