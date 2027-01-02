cmake_minimum_required(VERSION 3.22.1)
project(accugb_jni C)

add_library(accugb_jni SHARED accugb_jni.c)

target_include_directories(accugb_jni PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../include
)

add_library(accugb SHARED IMPORTED)
set_target_properties(accugb PROPERTIES
    IMPORTED_LOCATION ${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/libaccugb.so
)

target_link_libraries(accugb_jni accugb)
