cmake_minimum_required(VERSION 3.24)
project(mps2_widgets LANGUAGES C CXX)
find_package(Python3 3.11 REQUIRED COMPONENTS Interpreter)
set(board_config "${CMAKE_CURRENT_SOURCE_DIR}/../board.toml")
set(memory_map "${CMAKE_CURRENT_BINARY_DIR}/an386-memory.x")
add_custom_command(OUTPUT "${memory_map}"
  COMMAND "${Python3_EXECUTABLE}" "${CMAKE_CURRENT_SOURCE_DIR}/write-memory.py" "${board_config}" "${memory_map}"
  DEPENDS "${board_config}" "${CMAKE_CURRENT_SOURCE_DIR}/write-memory.py" VERBATIM)
add_custom_target(an386-memory DEPENDS "${memory_map}")
# Both architectures compile the same upstream sources, lv_conf.h and capture harness.
add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/../../../checks/lvgl-reference" reference)
add_dependencies(widgets-reference an386-memory)
target_sources(widgets-reference PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/startup.c")
set_target_properties(widgets-reference PROPERTIES LINKER_LANGUAGE C)
target_link_options(widgets-reference PRIVATE -nostartfiles -Wl,--gc-sections
  "-L${CMAKE_CURRENT_BINARY_DIR}" "-T${CMAKE_CURRENT_SOURCE_DIR}/link.ld")
target_link_libraries(widgets-reference PRIVATE -Wl,--start-group c m rdimon gcc -Wl,--end-group)
set_property(TARGET widgets-reference APPEND PROPERTY LINK_DEPENDS
  "${CMAKE_CURRENT_SOURCE_DIR}/link.ld" "${memory_map}")
