cmake_minimum_required(VERSION 3.22)
project(needledive_cactus)
if(NOT DEFINED CACTUS_SDK_DIR)
    message(FATAL_ERROR "Set CACTUS_SDK_DIR to the local Cactus SDK directory")
endif()
add_library(cactus_engine SHARED IMPORTED)
set_target_properties(cactus_engine PROPERTIES
    IMPORTED_LOCATION "${CACTUS_SDK_DIR}/lib/${ANDROID_ABI}/libcactus_engine.so"
    INTERFACE_INCLUDE_DIRECTORIES "${CACTUS_SDK_DIR}/include")
add_library(needledive_cactus SHARED bridge.cpp)
target_link_libraries(needledive_cactus cactus_engine)

target_compile_features(needledive_cactus PRIVATE cxx_std_17)
