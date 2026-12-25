# Builds Jolt and the trial's thin C layer over it into two static libraries.
cmake_minimum_required(VERSION 3.20)
project(slime_trial_jolt CXX)
# The shim is compiled as a target of the same project, so that it takes Jolt's definitions and
# instructions from Jolt itself: a mismatch would change the layout of its types.
add_subdirectory(${JOLT_SOURCE}/Build ${CMAKE_BINARY_DIR}/jolt)
add_library(jolt_shim STATIC jolt.cpp)
target_link_libraries(jolt_shim PUBLIC Jolt)
# As Jolt itself, which sets its own optimisation: `Distribution` gives this layer none.
target_compile_options(jolt_shim PRIVATE -O3 -fno-rtti -fno-exceptions)
