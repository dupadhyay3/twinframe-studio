# Lets scripts use the OBS frontend API, such as scenes and recording.
#
# OBS only builds that part together with its window, which this app replaces.
# CMake calls this provider in the scope of each folder that looks for a package,
# and only the scripting folders look for SWIG. So the option changes there and
# nowhere else. CMake then looks for the package as usual.
macro(twinframe_provide_dependency method package)
  if("${package}" STREQUAL "SWIG")
    set(ENABLE_FRONTEND ON)
  endif()
endmacro()

cmake_language(
  SET_DEPENDENCY_PROVIDER twinframe_provide_dependency
  SUPPORTED_METHODS FIND_PACKAGE
)
