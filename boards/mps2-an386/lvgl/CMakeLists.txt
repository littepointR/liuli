cmake_minimum_required(VERSION 3.24)
project(mps2_an386_lvgl LANGUAGES C)
find_package(Python3 3.11 REQUIRED COMPONENTS Interpreter)
set(board_config "${CMAKE_CURRENT_SOURCE_DIR}/../board.toml")
set(memory_map "${CMAKE_CURRENT_BINARY_DIR}/an386-memory.x")
add_custom_command(OUTPUT "${memory_map}"
  COMMAND "${Python3_EXECUTABLE}" "${CMAKE_CURRENT_SOURCE_DIR}/write-memory.py" "${board_config}" "${memory_map}"
  DEPENDS "${board_config}" "${CMAKE_CURRENT_SOURCE_DIR}/write-memory.py" VERBATIM)
add_custom_target(an386-memory DEPENDS "${memory_map}")
add_library(mps2_an386_lvgl OBJECT "${CMAKE_CURRENT_SOURCE_DIR}/startup.c")
add_dependencies(mps2_an386_lvgl an386-memory)
target_link_options(mps2_an386_lvgl INTERFACE -nostartfiles -Wl,--gc-sections
  "-L${CMAKE_CURRENT_BINARY_DIR}" "-T${CMAKE_CURRENT_SOURCE_DIR}/link.ld")
target_link_libraries(mps2_an386_lvgl INTERFACE -Wl,--start-group c m rdimon gcc -Wl,--end-group)
set_property(TARGET mps2_an386_lvgl APPEND PROPERTY INTERFACE_LINK_DEPENDS
  "${CMAKE_CURRENT_SOURCE_DIR}/link.ld" "${memory_map}")
