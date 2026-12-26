# The Qt side of the app. Built by scripts/build-app.sh.
cmake_minimum_required(VERSION 3.28)
project(twinframe-bridge LANGUAGES CXX)

set(OBS_SOURCE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../vendor/obs-studio" CACHE PATH "OBS Studio source")
set(OBS_BUILD_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../build/obs" CACHE PATH "OBS Studio build folder")
set(OBS_BUILD_CONFIG "RelWithDebInfo" CACHE STRING "OBS Studio build configuration")
option(BUILD_TEST_PLUGIN "Build the dock plugin used for testing" ON)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_CXX_VISIBILITY_PRESET hidden)
if(MSVC)
  add_compile_options(/W4 /utf-8)
else()
  add_compile_options(-Wall -Wextra)
endif()

find_package(Qt6 6.8 REQUIRED COMPONENTS Widgets Quick QuickWidgets)

# Xcode and Visual Studio builds add a folder per configuration.
if(WIN32 OR APPLE)
  set(config_dir "/${OBS_BUILD_CONFIG}")
endif()
file(GLOB prebuilt_includes "${OBS_SOURCE_DIR}/.deps/obs-deps-[0-9]*/include")

add_library(obs-libs INTERFACE)
target_include_directories(
  obs-libs
  SYSTEM
  INTERFACE
    "${OBS_SOURCE_DIR}/libobs"
    "${OBS_SOURCE_DIR}/frontend/api"
    "${OBS_BUILD_DIR}/config"
    ${prebuilt_includes}
)
target_link_directories(
  obs-libs
  INTERFACE "${OBS_BUILD_DIR}/libobs${config_dir}" "${OBS_BUILD_DIR}/frontend/api${config_dir}"
)
if(APPLE)
  target_link_options(obs-libs INTERFACE "-F${OBS_BUILD_DIR}/libobs${config_dir}")
  target_link_libraries(
    obs-libs
    INTERFACE "-framework libobs" "${OBS_BUILD_DIR}/frontend/api${config_dir}/obs-frontend-api.dylib"
  )
else()
  target_link_libraries(obs-libs INTERFACE obs obs-frontend-api)
endif()

add_library(twinframe-bridge SHARED
  bridge.cpp
  bridge.h
  frontend-api.cpp
  frontend-api.hpp
  live-window.cpp
  live-window.hpp
  log.cpp
  main-window.cpp
  main-window.hpp
  plugin-style.cpp
  plugin-style.hpp
  web-docks.cpp
  web-docks.hpp
)
target_include_directories(
  twinframe-bridge
  SYSTEM
  PRIVATE "${OBS_SOURCE_DIR}/plugins/obs-browser/panel"
)
target_link_libraries(twinframe-bridge PRIVATE obs-libs Qt6::Widgets Qt6::Quick Qt6::QuickWidgets)

if(APPLE)
  enable_language(OBJCXX)
  target_sources(twinframe-bridge PRIVATE application.mm)
  target_link_libraries(twinframe-bridge PRIVATE "-framework AppKit")
endif()

# The icon and version of the program. Cargo links this file into it.
if(WIN32)
  file(STRINGS ../Cargo.toml version_line REGEX "^version = " LIMIT_COUNT 1)
  string(REGEX MATCH "[0-9]+\\.[0-9]+\\.[0-9]+" APP_VERSION "${version_line}")
  string(REPLACE "." "," APP_VERSION_NUMBERS "${APP_VERSION}")
  file(STRINGS ../packaging/publisher.txt APP_PUBLISHER LIMIT_COUNT 1)
  cmake_path(SET PACKAGING_DIR NORMALIZE "${CMAKE_CURRENT_SOURCE_DIR}/../packaging")
  set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    ../Cargo.toml ../packaging/publisher.txt)
  configure_file(../packaging/windows.rc.in app.rc @ONLY)
  add_custom_command(
    OUTPUT app.res
    COMMAND rc /nologo /fo app.res app.rc
    DEPENDS "${CMAKE_CURRENT_BINARY_DIR}/app.rc" "${PACKAGING_DIR}/icon.ico"
    VERBATIM
  )
  add_custom_target(app-resources ALL DEPENDS app.res)
endif()

if(BUILD_TEST_PLUGIN)
  add_library(test-dock MODULE tests/test-dock/test-dock.cpp)
  target_link_libraries(test-dock PRIVATE obs-libs Qt6::Widgets)
  set_target_properties(test-dock PROPERTIES PREFIX "")
endif()
