cmake_minimum_required(VERSION 3.24)
project(mps2_widgets LANGUAGES C CXX)
# Both architectures compile the same upstream sources, lv_conf.h and capture harness.
add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/../../../checks/lvgl-reference" reference)
target_sources(widgets-reference PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/startup.c")
set_target_properties(widgets-reference PROPERTIES LINKER_LANGUAGE C)
target_link_options(widgets-reference PRIVATE -nostartfiles -Wl,--gc-sections
  "-L${CMAKE_CURRENT_SOURCE_DIR}/.." "-T${CMAKE_CURRENT_SOURCE_DIR}/link.ld")
target_link_libraries(widgets-reference PRIVATE -Wl,--start-group c m rdimon gcc -Wl,--end-group)
set_property(TARGET widgets-reference APPEND PROPERTY LINK_DEPENDS
  "${CMAKE_CURRENT_SOURCE_DIR}/link.ld" "${CMAKE_CURRENT_SOURCE_DIR}/../memory.x")
