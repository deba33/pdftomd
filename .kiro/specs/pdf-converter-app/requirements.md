# Requirements Document

## Introduction

A GUI desktop application for Windows 10/11, built with the Tauri framework and packaged as .exe or .msix. The application converts PDF files to Markdown, HTML, or a hybrid MD+HTML format using the opendataloader-pdf library as the parsing backend. Users can configure page selection, image output settings, and view conversion progress through an optional console log.

## Glossary

- **App**: The PDF Converter desktop application built with Tauri, targeting Windows 10/11
- **Converter_Backend**: The opendataloader-pdf Python library responsible for parsing PDF files and producing Markdown, HTML, or hybrid output
- **PDF_File**: A Portable Document Format file loaded by the user for conversion
- **Output_Folder**: The directory where converted files and extracted images are placed, named after the source PDF file by default
- **Image_Folder**: A subdirectory named "image" within the Output_Folder that contains extracted images
- **Page_Range**: A user-specified selection of pages using ranges (a-b), comma-separated values (a, b, d), or mixed notation (a, b, d-g)
- **Console_Log**: A toggleable panel within the App that displays real-time conversion progress and diagnostic messages
- **Output_Format**: The target format for conversion: Markdown, HTML, or hybrid MD+HTML

## Requirements

### Requirement 1: PDF File Loading

**User Story:** As a user, I want to load a PDF file into the application, so that I can convert it to my desired output format.

#### Acceptance Criteria

1. THE App SHALL provide a file picker dialog that filters for PDF files (.pdf extension)
2. WHEN a PDF file is selected, THE App SHALL display the file name and file size (formatted as bytes for sizes under 1 KB, KB for sizes under 1 MB, or MB for sizes 1 MB and above, rounded to two decimal places) in the main interface
3. WHEN a PDF file is selected, THE App SHALL validate that the file exists, is not locked by another process, and is readable by the current user
4. IF the selected file is not a valid PDF (determined by verifying the file begins with the PDF header signature "%PDF"), THEN THE App SHALL display an error message indicating the file is not a recognized PDF format
5. IF the selected file cannot be read due to file system permissions or the file being locked by another process, THEN THE App SHALL display an error message indicating the file is inaccessible

### Requirement 2: Output Format Selection

**User Story:** As a user, I want to choose between Markdown, HTML, or hybrid MD+HTML output formats, so that I get the converted content in my preferred format.

#### Acceptance Criteria

1. THE App SHALL present three mutually exclusive output format options: Markdown, HTML, and hybrid MD+HTML, with the currently selected option visually distinguished from the unselected options
2. THE App SHALL default to Markdown as the selected output format when the application is first launched or when a new PDF is loaded
3. WHEN the user selects an output format, THE App SHALL use that format for the conversion process and the converted output file SHALL have the corresponding extension (.md for Markdown, .html for HTML, or both .md and .html for hybrid)

### Requirement 3: Page Selection

**User Story:** As a user, I want to specify which pages to convert, so that I can extract only the content I need.

#### Acceptance Criteria

1. THE App SHALL provide a text input field (maximum 500 characters) for page selection, accepting 1-indexed page numbers
2. THE App SHALL accept page ranges in the format "a-b" (e.g., "1-5") where a is less than or equal to b
3. THE App SHALL accept comma-separated page numbers in the format "a, b, d" (e.g., "1, 3, 7"), ignoring leading and trailing whitespace around each number
4. THE App SHALL accept mixed notation combining ranges and individual pages (e.g., "1, 3, 5-10")
5. WHEN the page selection field is left empty, THE App SHALL convert all pages in the PDF
6. IF the page selection contains invalid syntax (non-numeric characters other than commas, hyphens, and whitespace, or reversed ranges where a > b), THEN THE App SHALL display a validation error describing the expected format with an example
7. IF the page selection references pages beyond the PDF page count or pages less than 1, THEN THE App SHALL display an error indicating the valid page range (1 to N where N is the total page count)

### Requirement 4: Password-Protected PDF Support

**User Story:** As a user, I want to provide a password for encrypted PDFs, so that I can convert protected documents.

#### Acceptance Criteria

1. THE App SHALL provide a password input field with masked characters, accepting up to 128 characters
2. WHEN a password is provided, THE Converter_Backend SHALL use the password to decrypt the PDF before conversion
3. IF the provided password is incorrect, THEN THE App SHALL display an error message indicating the password is invalid
4. WHEN no password is provided for an unencrypted PDF, THE Converter_Backend SHALL proceed with conversion normally
5. IF no password is provided for an encrypted PDF, THEN THE App SHALL display an error message indicating a password is required
6. IF a password is provided for an unencrypted PDF, THEN THE Converter_Backend SHALL ignore the password and proceed with conversion normally

### Requirement 5: Console Log Toggle

**User Story:** As a user, I want to toggle a console log view, so that I can monitor conversion progress and diagnose issues.

#### Acceptance Criteria

1. THE App SHALL provide a toggle control (yes/no) for the console log panel
2. THE App SHALL default the console log toggle to "no" (hidden)
3. WHILE the console log is toggled on, THE App SHALL display output from the Converter_Backend including progress messages, warnings, and errors within 1 second of their generation, up to a maximum of 10,000 lines
4. WHEN the console log is toggled off, THE App SHALL hide the console log panel while retaining its contents so that toggling back on reveals all previously accumulated messages
5. WHEN a new conversion is initiated, THE App SHALL clear the previous console log contents
6. WHEN the console log is toggled on during an in-progress conversion, THE App SHALL display all messages accumulated since the conversion started

### Requirement 6: Image Format Selection

**User Story:** As a user, I want to choose the format for extracted images, so that I get images in my preferred format.

#### Acceptance Criteria

1. THE App SHALL present three mutually exclusive image format options: PNG, JPEG, and WebP
2. THE App SHALL default to PNG as the selected image format
3. WHEN the user selects an image format, THE Converter_Backend SHALL extract and save all images from the converted pages in the selected format with the corresponding file extension (.png, .jpg, or .webp)
4. IF the Converter_Backend fails to extract an image in the selected format, THEN THE App SHALL log the failure in the Console_Log and continue processing remaining images

### Requirement 7: Image Quality Selection

**User Story:** As a user, I want to set the quality level for extracted images, so that I can balance file size and image clarity.

#### Acceptance Criteria

1. THE App SHALL present four image quality options: 50%, 75%, 90%, and 100%
2. THE App SHALL default to 90% as the selected image quality
3. WHEN the user selects an image quality level, THE Converter_Backend SHALL use that percentage as the compression quality parameter during image extraction, where 100% produces the highest fidelity output and 50% produces the most compressed output
4. IF the selected image format is PNG, THEN THE App SHALL disable the image quality selection and THE Converter_Backend SHALL extract images at lossless quality regardless of the quality setting

### Requirement 8: Output Folder Structure

**User Story:** As a user, I want the converted output organized in a predictable folder structure, so that I can easily find my files.

#### Acceptance Criteria

1. WHEN conversion is initiated, THE App SHALL create an Output_Folder in the same parent directory as the source PDF_File, named after the source PDF file (without extension) by default
2. THE App SHALL provide an editable text field (maximum 200 characters) allowing the user to modify the Output_Folder name before conversion
3. IF the user-specified Output_Folder name contains characters invalid for Windows folder names, THEN THE App SHALL display a validation error indicating the disallowed characters
4. WHEN conversion is initiated, THE App SHALL create an Image_Folder named "image" inside the Output_Folder
5. THE Converter_Backend SHALL save all extracted images into the Image_Folder
6. THE Converter_Backend SHALL save the converted file inside the Output_Folder using the same base name as the source PDF_File with the appropriate format extension (.md, .html, or .md and .html for hybrid)
7. IF the Output_Folder already exists, THEN THE App SHALL prompt the user to confirm overwrite or choose a different name

### Requirement 9: Conversion Execution

**User Story:** As a user, I want to start the conversion process and see its status, so that I know when my file is ready.

#### Acceptance Criteria

1. THE App SHALL provide a "Convert" button that is enabled only when a valid PDF file is loaded and all required settings are configured
2. WHILE conversion is in progress, THE App SHALL disable the "Convert" button and display a visual activity indicator (spinner or progress bar)
3. WHEN conversion completes successfully, THE App SHALL display a success message with the path to the Output_Folder
4. IF an error occurs during conversion, THEN THE App SHALL display an error message with details from the Converter_Backend
5. WHEN the user clicks the "Convert" button, THE App SHALL invoke the Converter_Backend with the user-specified parameters: input file, output format, page selection, password, image format, and image quality
6. WHEN conversion completes (either successfully or with an error), THE App SHALL re-enable the "Convert" button and hide the activity indicator

### Requirement 10: Application Packaging

**User Story:** As a user, I want the application packaged as a Windows installer, so that I can install and run it easily on Windows 10 or Windows 11.

#### Acceptance Criteria

1. THE App SHALL be packaged as at least one of the following installer formats: .exe installer or .msix package, compatible with Windows 10 and Windows 11
2. THE App SHALL bundle the Tauri runtime and all runtime dependencies required by the frontend and backend so that no additional software installation is required by the user
3. THE App SHALL bundle the Converter_Backend (opendataloader-pdf) and its Java runtime dependency so the user does not need to install Java separately
4. WHEN the user runs the installer on a supported Windows version, THE App SHALL install successfully and create a launch shortcut without requiring administrator privileges beyond the initial installation authorization
5. WHEN the App is launched after installation, THE App SHALL start and display the main interface within 10 seconds on a machine meeting minimum hardware requirements
6. THE App SHALL provide an uninstall option accessible from Windows Settings (Apps & Features) that removes all installed application files
